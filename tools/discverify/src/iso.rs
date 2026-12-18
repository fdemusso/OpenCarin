//! Read-only memory-mapped ISO 9660 image with a flat file table (adapted from carindb-rs/src/iso.rs).
use memmap2::Mmap;
use std::collections::HashMap;
use std::fs::File;
use std::io;
use std::path::Path;

pub const ISO_SECTOR: usize = 2048;

#[derive(Clone, Debug)]
pub struct IsoFile {
    pub path: String,
    pub lba: u32,
    pub size: u32,
}

pub struct IsoImage {
    mmap: Mmap,
    pub files: HashMap<String, IsoFile>,
}

fn bad(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg.to_string())
}

impl IsoImage {
    pub fn open<P: AsRef<Path>>(path: P) -> io::Result<Self> {
        let file = File::open(path)?;
        // Read-only mapping; the file is never written.
        let mmap = unsafe { Mmap::map(&file)? };
        let mut iso = IsoImage { mmap, files: HashMap::new() };
        iso.read_pvd()?;
        Ok(iso)
    }

    pub fn len(&self) -> usize {
        self.mmap.len()
    }

    /// The whole image (read-only mapping).
    pub fn bytes(&self) -> &[u8] {
        &self.mmap
    }

    fn read_pvd(&mut self) -> io::Result<()> {
        let o = 16 * ISO_SECTOR;
        if self.mmap.len() < o + 190 || self.mmap[o] != 1 || &self.mmap[o + 1..o + 6] != b"CD001" {
            return Err(bad("not a valid ISO 9660 primary volume descriptor"));
        }
        let rec = &self.mmap[o + 156..o + 190];
        let lba = u32::from_le_bytes(rec[2..6].try_into().unwrap());
        let size = u32::from_le_bytes(rec[10..14].try_into().unwrap());
        self.files = self.walk(lba, size, "", 0)?;
        Ok(())
    }

    fn walk(&self, lba: u32, size: u32, prefix: &str, depth: u32) -> io::Result<HashMap<String, IsoFile>> {
        if depth > 16 {
            return Err(bad("directory nesting too deep"));
        }
        let mut files = HashMap::new();
        let start = lba as usize * ISO_SECTOR;
        let end = start + size as usize;
        if end > self.mmap.len() {
            return Err(bad("directory extent beyond the image"));
        }
        let mut pos = start;
        while pos < end {
            let rec_len = self.mmap[pos] as usize;
            if rec_len == 0 {
                pos = (pos / ISO_SECTOR + 1) * ISO_SECTOR;
                continue;
            }
            if pos + 33 >= end {
                break;
            }
            let name_len = self.mmap[pos + 32] as usize;
            let mut name = String::from_utf8_lossy(&self.mmap[pos + 33..pos + 33 + name_len]).to_string();
            if name_len == 1 && (name == "\0" || name == "\u{1}") {
                pos += rec_len;
                continue;
            }
            if let Some(semi) = name.find(';') {
                name.truncate(semi);
            }
            let full = if prefix.is_empty() { format!("/{name}") } else { format!("{prefix}/{name}") };
            let flags = self.mmap[pos + 25];
            let ext_lba = u32::from_le_bytes(self.mmap[pos + 2..pos + 6].try_into().unwrap());
            let ext_size = u32::from_le_bytes(self.mmap[pos + 10..pos + 14].try_into().unwrap());
            if flags & 0x02 != 0 {
                files.extend(self.walk(ext_lba, ext_size, &full, depth + 1)?);
            } else {
                files.insert(full.clone(), IsoFile { path: full, lba: ext_lba, size: ext_size });
            }
            pos += rec_len;
        }
        Ok(files)
    }

    /// Bytes of `file` from `offset`, at most `length`, clamped to the file.
    pub fn read(&self, file: &IsoFile, offset: usize, length: usize) -> &[u8] {
        let base = file.lba as usize * ISO_SECTOR;
        let size = file.size as usize;
        let s = offset.min(size);
        let e = offset.saturating_add(length).min(size);
        let (a, b) = (base + s, base + e);
        if b > self.mmap.len() {
            return &[];
        }
        &self.mmap[a..b]
    }
}
