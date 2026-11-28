//! A DVD-era CARiN image: DB_0 and DB_1 in one virtual 512-byte sector space (window 0x400000).
use crate::iso::{IsoFile, IsoImage};
use flate2::read::ZlibDecoder;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::io::Read;
use std::path::Path;

pub const WINDOW: usize = 0x400000;
pub const SECTOR: usize = 512;

thread_local! {
    static QUIET: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Install a panic hook that stays silent while `quietly` is running a closure that is allowed
/// to fail (expected decoder errors) and prints the usual message otherwise.
pub fn install_panic_hook() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if !QUIET.with(|q| q.get()) {
            prev(info);
        }
    }));
}

/// Run `f`, turning a panic into `Err` without printing it.
pub fn quietly<R>(f: impl FnOnce() -> R) -> Result<R, ()> {
    QUIET.with(|q| q.set(true));
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).map_err(|_| ());
    QUIET.with(|q| q.set(false));
    r
}

pub struct Hdr {
    pub bid: u32,
    pub btype: u16,
    pub cf: u8,
    pub us: u8,
}

impl Hdr {
    pub fn parse(b: &[u8]) -> Hdr {
        Hdr { bid: be32(b, 0), btype: be16(b, 4), cf: b[6], us: b[7] }
    }
}

pub fn be16(d: &[u8], o: usize) -> u16 {
    u16::from_be_bytes(d[o..o + 2].try_into().unwrap())
}
pub fn be32(d: &[u8], o: usize) -> u32 {
    u32::from_be_bytes(d[o..o + 4].try_into().unwrap())
}
pub fn bei32(d: &[u8], o: usize) -> i32 {
    be32(d, o) as i32
}
pub fn bei16(d: &[u8], o: usize) -> i16 {
    be16(d, o) as i16
}

/// NUL-terminated Latin-1 string at `o` (panics if there is no NUL, like Python's `bytes.index`).
pub fn cstr(d: &[u8], o: usize) -> String {
    let end = o + d[o..].iter().position(|&c| c == 0).expect("no NUL terminator");
    d[o..end].iter().map(|&c| c as char).collect()
}

/// Inflate the zlib payload of a CF=2 block (`raw` includes the 8-byte header and any padding
/// after the stream). Returns false on any zlib error. `out` is cleared first.
pub fn inflate(raw: &[u8], out: &mut Vec<u8>) -> bool {
    out.clear();
    if raw.len() < 8 {
        return false;
    }
    ZlibDecoder::new(&raw[8..]).read_to_end(out).is_ok()
}

pub struct Disc {
    pub img: IsoImage,
    pub files: [IsoFile; 2],
    pub iso_size: u64,
    touched: AtomicUsize,
}

/// Mapped file pages count towards the process working set until the OS trims them. To keep the
/// resident size small on Windows the working set is emptied every TRIM_EVERY bytes read; the
/// pages stay in the standby cache and are faulted back in on demand.
pub const TRIM_EVERY: usize = 256 << 20;

#[cfg(windows)]
pub fn trim_working_set() {
    extern "system" {
        fn GetCurrentProcess() -> isize;
        fn K32EmptyWorkingSet(h: isize) -> i32;
    }
    unsafe {
        K32EmptyWorkingSet(GetCurrentProcess());
    }
}
#[cfg(not(windows))]
pub fn trim_working_set() {}

impl Disc {
    pub fn open<P: AsRef<Path>>(path: P) -> Result<Disc, String> {
        let img = IsoImage::open(path.as_ref()).map_err(|e| format!("{}: {e}", path.as_ref().display()))?;
        let f = |n: &str| img.files.get(n).cloned().ok_or_else(|| format!("{n} not found in the image"));
        let files = [f("/DB/DB_0")?, f("/DB/DB_1")?];
        let iso_size = img.len() as u64;
        Ok(Disc { img, files, iso_size, touched: AtomicUsize::new(0) })
    }

    /// `n` sectors from virtual sector `v` (clamped to the file end).
    pub fn raw(&self, v: usize, n: usize) -> &[u8] {
        let (i, loc) = (v / WINDOW, v % WINDOW);
        // every call faults in at least one 4 KiB page
        let cost = (n * SECTOR).max(4096);
        let t = self.touched.fetch_add(cost, Ordering::Relaxed) + cost;
        if t >= TRIM_EVERY {
            self.touched.store(0, Ordering::Relaxed);
            trim_working_set();
        }
        self.img.read(&self.files[i], loc * SECTOR, n * SECTOR)
    }

    pub fn nsec(&self, idx: usize) -> usize {
        self.files[idx].size as usize / SECTOR
    }

    /// Visit every block in file order with the lenient rule used by the system-block and POI
    /// checks: the root block of DB_0 spans 2 sectors, everything else advances by BLOCK_ID & 0xFF.
    pub fn walk_loose<F: FnMut(usize, &Hdr)>(&self, mut f: F) {
        for idx in 0..2 {
            let nsec = self.nsec(idx);
            let mut s = 0usize;
            while s < nsec {
                let v = idx * WINDOW + s;
                let h = Hdr::parse(self.raw(v, 1));
                f(v, &h);
                let ln = if idx == 0 && s == 0 { 2 } else { (h.bid & 0xFF) as usize };
                assert!(ln > 0, "zero-length block at virtual sector {v:#x}");
                s += ln;
            }
        }
    }

    /// Visit every block like `carin.parser.iso.CarinVolume.walk`: a sector whose BLOCK_ID does
    /// not name itself (or has length 0) is skipped one sector at a time.
    pub fn walk_strict<F: FnMut(usize, &Hdr)>(&self, mut f: F) {
        for idx in 0..2 {
            let nsec = self.nsec(idx);
            let mut s = 0usize;
            while s < nsec {
                let v = idx * WINDOW + s;
                let h = Hdr::parse(self.raw(v, 1));
                let ln = (h.bid & 0xFF) as usize;
                if (h.bid >> 8) as usize != v || ln == 0 {
                    s += 1;
                    continue;
                }
                f(v, &h);
                s += ln;
            }
        }
    }

    /// Decode the block named by `bid` as CF=0 (plain) or CF=2 (header + inflated body).
    /// Returns (type, cf, bytes); bytes is None for other compression flags.
    pub fn decode(&self, bid: u32) -> (u16, u8, Option<Vec<u8>>) {
        let r = self.raw((bid >> 8) as usize, (bid & 0xFF) as usize);
        if r.len() < 8 {
            // BLOCK_ID points outside the file (hole of the window, or past the end)
            return (0xFFFF, 0xFF, None);
        }
        let h = Hdr::parse(r);
        match h.cf {
            0 => (h.btype, 0, Some(r.to_vec())),
            2 => {
                let mut body = Vec::new();
                assert!(inflate(r, &mut body), "zlib error in block {bid:#x}");
                let mut d = r[..8].to_vec();
                d.extend_from_slice(&body);
                (h.btype, 2, Some(d))
            }
            cf => (h.btype, cf, None),
        }
    }
}

/// Pass/fail collector mirroring the Python `ok()` helpers.
#[derive(Default)]
pub struct Report {
    pub fails: Vec<String>,
}

impl Report {
    /// Print `PASS msg` / `FAIL msg` (with an optional group prefix) and record failures.
    pub fn ok(&mut self, group: &str, cond: bool, msg: impl AsRef<str>) -> bool {
        let m = if group.is_empty() { msg.as_ref().to_string() } else { format!("{group} {}", msg.as_ref()) };
        println!("{}{}", if cond { "PASS " } else { "FAIL " }, m);
        if !cond {
            self.fails.push(m);
        }
        cond
    }

    pub fn summary(&self) -> i32 {
        println!("SUMMARY {} {} failed assertions", if self.fails.is_empty() { "PASS" } else { "FAIL" }, self.fails.len());
        if self.fails.is_empty() { 0 } else { 1 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_exit_code_follows_failures() {
        let mut r = Report::default();
        assert!(r.ok("G", true, "fine"));
        assert_eq!(r.summary(), 0);
        assert!(!r.ok("G", false, "broken"));
        assert_eq!(r.summary(), 1);
        assert_eq!(r.fails, vec!["G broken".to_string()]);
    }

    #[test]
    fn readers_are_big_endian() {
        let d = [0x12, 0x34, 0x56, 0x78, 0xFF, 0xFE];
        assert_eq!(be16(&d, 0), 0x1234);
        assert_eq!(be32(&d, 0), 0x12345678);
        assert_eq!(bei16(&d, 4), -2);
        assert_eq!(bei32(&d, 2), 0x5678FFFEu32 as i32);
    }

    #[test]
    fn inflate_ignores_padding_and_rejects_garbage() {
        use flate2::{write::ZlibEncoder, Compression};
        use std::io::Write;
        let mut e = ZlibEncoder::new(Vec::new(), Compression::default());
        e.write_all(&[7u8; 100]).unwrap();
        let z = e.finish().unwrap();
        let mut raw = vec![0u8; 8];
        raw.extend(&z);
        raw.extend(vec![0u8; 50]); // sector padding after the stream
        let mut out = Vec::new();
        assert!(inflate(&raw, &mut out));
        assert_eq!(out, vec![7u8; 100]);
        let mut bad = vec![0u8; 8];
        bad.extend([0x78, 0x9C, 1, 2, 3]);
        assert!(!inflate(&bad, &mut out));
    }
}