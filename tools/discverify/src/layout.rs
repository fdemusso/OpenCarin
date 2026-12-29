//! `discverify layout`: port of evidence/checks/arch_dvd_layout.py
//! (virtual sector space, block chain, headers, superblock, RECORD_SIZE_TABLE, BLOCK_MAP).
use crate::disc::{be16, be32, inflate, trim_working_set, Disc, Hdr, Report, SECTOR, TRIM_EVERY, WINDOW};
use crate::profile::{self, LayoutExpect};
use crate::rst_doc::DOC_RST;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// (length in sectors, type, compression flag, usize)
pub type Info = (u8, u16, u8, u8);

pub struct Chain {
    pub end: usize,
    pub first: Option<u32>,
    /// (sector within the file, BLOCK_ID found there, expected virtual sector)
    pub error: Option<(usize, u32, usize)>,
}

/// Walk the block chain of one file (`data` = its bytes, `idx` = 0 for DB_0, 1 for DB_1),
/// inserting every block into `blocks` keyed by virtual sector. Stops at the first block whose
/// BLOCK_ID does not name its own virtual sector or has length 0.
pub fn walk_chain(data: &[u8], idx: usize, blocks: &mut HashMap<u32, Info>) -> Chain {
    let nsec = data.len() / SECTOR;
    let mut s = 0usize;
    let mut first = None;
    let mut error = None;
    let mut next_trim = TRIM_EVERY / SECTOR;
    while s < nsec {
        if s >= next_trim {
            trim_working_set();
            next_trim = s + TRIM_EVERY / SECTOR;
        }
        let h = Hdr::parse(&data[s * SECTOR..]);
        let v = idx * WINDOW + s;
        let mut length = (h.bid & 0xFF) as usize;
        if v == 0 {
            length = 2; // the root declares length 1 but spans 2 sectors (section 3.1)
        }
        if (h.bid >> 8) as usize != v || length == 0 {
            error = Some((s, h.bid, v));
            break;
        }
        if first.is_none() {
            first = Some(h.bid);
        }
        blocks.insert(v as u32, (length as u8, h.btype, h.cf, h.us));
        s += length;
    }
    Chain { end: s, first, error }
}

fn hexlist(v: impl IntoIterator<Item = u16>) -> String {
    format!("[{}]", v.into_iter().map(|t| format!("{t:#x}")).collect::<Vec<_>>().join(", "))
}

pub fn run(path: &str, sample_zlib: usize, no_counts: bool) -> i32 {
    let disc = match Disc::open(path) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    let mut r = Report::default();
    let cd = profile::cd_id(&disc);
    let px: Option<&LayoutExpect> = cd.as_deref().and_then(profile::layout_for);
    println!("INFO CD-ID from /ABSTRACT: {}", cd.as_deref().unwrap_or("?"));
    if !no_counts {
        r.ok("P", px.is_some(), format!("an expected-value profile exists for CD-ID {}", cd.as_deref().unwrap_or("?")));
    }
    let px = px.unwrap_or(&profile::LAYOUT_21708);
    let isosize = disc.iso_size;
    r.ok("W", isosize % 2048 == 0, format!("image size {isosize} is a whole number of 2048-byte ISO sectors ({})", isosize / 2048));

    let mut blocks: HashMap<u32, Info> = HashMap::new();
    for idx in 0..2 {
        let f = &disc.files[idx];
        let nsec = f.size as usize / SECTOR;
        r.ok("W", (f.size as usize).is_multiple_of(SECTOR), format!("{} size {} is a multiple of 512", f.path, f.size));
        let data = disc.img.read(f, 0, f.size as usize);
        let ch = walk_chain(data, idx, &mut blocks);
        if let Some((s, bid, v)) = ch.error {
            r.ok("C", false, format!("{} sector {s:#x}: BLOCK_ID {bid:#010x} does not name virtual sector {v:#x}", f.path));
        }
        r.ok("C", ch.end == nsec, format!("{}: chain ends exactly at the end of the file ({} / {nsec} sectors)", f.path, ch.end));
        if idx == 1 {
            let first = ch.first.unwrap_or(0);
            r.ok("W", ch.first == Some(px.db1_first), format!("first block of DB_1 has BLOCK_ID {first:#x} (expect {:#x})", px.db1_first));
        }
    }
    let n0 = disc.files[0].size as usize / SECTOR;
    r.ok(
        "W",
        n0 == px.db0_sectors,
        format!("DB_0 holds {n0} sectors (last {}); {} sectors of the window are absent ({n0:#x}..0x3FFFFF)", n0 - 1, WINDOW - n0),
    );
    let last1 = WINDOW + disc.files[1].size as usize / SECTOR - 1;
    r.ok("W", last1 == px.db1_last, format!("DB_1 last virtual sector {last1} == {} ({last1:#x})", px.db1_last));

    let n = blocks.len();
    let mut cfc: BTreeMap<u8, u32> = BTreeMap::new();
    let mut types: BTreeMap<u16, u32> = BTreeMap::new();
    let mut cf1_n: BTreeMap<u16, u32> = BTreeMap::new();
    let (mut maxlen, mut maxus) = (0u8, 0u8);
    for &(len, t, cf, us) in blocks.values() {
        *cfc.entry(cf).or_default() += 1;
        *types.entry(t).or_default() += 1;
        if cf == 1 {
            *cf1_n.entry(t).or_default() += 1;
        }
        maxlen = maxlen.max(len);
        maxus = maxus.max(us);
    }
    r.ok("H", cfc.keys().all(|c| *c <= 2), format!("COMPRESSION_FLAG values {:?}", cfc.keys().collect::<Vec<_>>()));
    r.ok("H", blocks.values().all(|b| b.0 >= 1), "every block has length >= 1");
    println!("INFO max length {maxlen} max usize {maxus}");
    r.ok("H", maxlen == 96 && maxus == 96, format!("largest block {maxlen} sectors, largest UNCOMPRESSED_SIZE {maxus} sectors"));
    r.ok("H", !types.contains_key(&0x05), "no block of type 0x05");
    let cf1_types: Vec<u16> = cf1_n.keys().copied().collect();
    r.ok(
        "H",
        cf1_types == [0x00, 0x0E, 0x14, 0x15, 0x16, 0x1C, 0x1D, 0x1E],
        format!("CF=1 occurs only in types {}", hexlist(cf1_types.iter().copied())),
    );
    println!("INFO blocks {n}; COMPRESSION_FLAG counts {cfc:?}");
    println!("INFO per-type block counts {types:?}");
    println!(
        "INFO CF=1 blocks per type {{{}}}",
        cf1_n.iter().map(|(t, n)| format!("{t:#x}: {n}")).collect::<Vec<_>>().join(", ")
    );
    let g = |t: u16| cf1_n.get(&t).copied().unwrap_or(0);
    r.ok(
        "H",
        [g(0), g(0x14), g(0x15), g(0x16), g(0x1C), g(0x1D), g(0x1E)] == px.cf1,
        format!("CF=1 block counts for types 0x00/0x14/0x15/0x16/0x1C/0x1D/0x1E are {:?} (the oracle tables of 04)", px.cf1),
    );
    if !no_counts {
        r.ok("C", n == px.blocks, format!("block count {n} == {}", px.blocks));
        let want_cf: BTreeMap<u8, u32> = px.cf.iter().enumerate().map(|(i, c)| (i as u8, *c)).collect();
        r.ok("H", cfc == want_cf, format!("COMPRESSION_FLAG counts {cfc:?}"));
        let expect: BTreeMap<u16, u32> = px.types.iter().copied().collect();
        r.ok("H", types == expect, "per-type block counts equal the table of section 1.2");
    }

    // zlib blocks: the whole set, or a deterministic sample of N
    let mut z: Vec<u32> = blocks.iter().filter(|(_, b)| b.2 == 2).map(|(v, _)| *v).collect();
    z.sort_unstable();
    if sample_zlib > 0 && sample_zlib < z.len() {
        // deterministic xorshift partial shuffle (Python used random.sample with seed 1)
        let mut x: u64 = 0x9E3779B97F4A7C15;
        for i in 0..sample_zlib {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let j = i + (x % (z.len() - i) as u64) as usize;
            z.swap(i, j);
        }
        z.truncate(sample_zlib);
    }
    // two threads at most (machine-memory rule); each keeps one reusable inflate buffer
    let half = z.len().div_ceil(2).max(1);
    let badz: usize = std::thread::scope(|sc| {
        let hs: Vec<_> = z
            .chunks(half)
            .map(|part| {
                let (disc, blocks) = (&disc, &blocks);
                sc.spawn(move || {
                    let mut bad = 0usize;
                    let mut buf = Vec::new();
                    for v in part {
                        let (len, _, _, us) = blocks[v];
                        let raw = disc.raw(*v as usize, len as usize);
                        if !inflate(raw, &mut buf) || buf.len() != us as usize * 512 - 8 || raw[8] != 0x78 {
                            bad += 1;
                        }
                    }
                    bad
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().expect("inflate thread panicked")).sum()
    });
    r.ok("H", badz == 0, format!("{}/{} zlib blocks (CF=2) inflate to usize*512-8 bytes", z.len() - badz, z.len()));

    superblock(&disc, &blocks, &types, px, &mut r);
    r.summary()
}

fn superblock(disc: &Disc, blocks: &HashMap<u32, Info>, types: &BTreeMap<u16, u32>, px: &LayoutExpect, r: &mut Report) {
    let sb = disc.raw(0, 2);
    let (bid, bt, cf, us) = (be32(sb, 0), be16(sb, 4), sb[6], sb[7]);
    r.ok("S", (bid, bt, cf, us) == (1, 0x12, 0, 0), format!("root header {bid:#x} type {bt:#x} cf {cf} usize {us}"));
    r.ok("S", (be16(sb, 8), be16(sb, 10)) == (0x60, 1), "SECTION_DESCRIPTOR[0] = {0x60, 1}");
    let dbrel = be16(sb, 0x1A);
    let subrel = be16(sb, 0x22);
    println!("INFO DB-REL (+0x1A) = {dbrel} ; +0x22 = {subrel:#x}");
    r.ok("S", dbrel == 34 && subrel == 0x60, "+0x1A = 34 (DB-REL) and +0x22 = 0x0060");
    let (rst_off, rst_cnt) = (be16(sb, 0x28) as usize, be16(sb, 0x2A) as usize);
    r.ok("S", (rst_off, rst_cnt) == (0xA6, 0x5D), "RECORD_SIZE_TABLE descriptor at +0x28/+0x2A = {0xA6, 93}");
    let rst_pairs: Vec<(u16, u16)> = (0..rst_cnt).map(|i| (be16(sb, rst_off + 4 * i), be16(sb, rst_off + 4 * i + 2))).collect();
    let rst: BTreeMap<u16, u16> = rst_pairs.iter().copied().collect();
    let ids: Vec<u16> = rst_pairs.iter().map(|p| p.0).collect();
    let mut want_ids: Vec<u16> = (1..0x5B).collect();
    want_ids.extend([0x8A, 0x97, 0x9D]);
    r.ok("S", ids == want_ids, "RST ids are 0x01..0x5A then 0x8A, 0x97, 0x9D");
    let t = |k: u16| rst.get(&k).copied();
    r.ok(
        "S",
        (t(0x08), t(0x09), t(0x0B), t(0x40), t(0x46), t(0x17), t(0x9D))
            == (Some(0x20), Some(0x1A), Some(0x74), Some(10), Some(0x64), Some(0x174), Some(0x16)),
        "RST spot values T[0x08]=32 T[0x09]=26 T[0x0B]=116 T[0x40]=10 T[0x46]=100 T[0x17]=0x174 T[0x9D]=22",
    );
    let doc: BTreeMap<u16, u16> = DOC_RST.iter().copied().collect();
    let mut msg = String::from("all 93 RECORD_SIZE_TABLE values equal the table printed in section 3.2");
    if rst != doc {
        let keys: BTreeSet<u16> = rst.keys().chain(doc.keys()).copied().collect();
        let diff: Vec<String> = keys
            .into_iter()
            .filter(|k| rst.get(k) != doc.get(k))
            .map(|k| format!("{k:#x}: ({:?}, {:?})", rst.get(&k), doc.get(&k)))
            .collect();
        msg += &format!(" (differences: {{{}}})", diff.join(", "));
    }
    r.ok("S", rst == doc, msg);
    let tl: Vec<u16> = (0..30).map(|i| be16(sb, 0x68 + 2 * i)).collect();
    let want_tl: Vec<u16> = (0..0x1F).filter(|t| *t != 5).collect();
    r.ok("S", tl == want_tl, "BLOCK_TYPE_LIST = 0x00..0x1E without 0x05 (30 x u16 at 0x68)");
    r.ok("S", be32(sb, 0x60) == 0x304, "S0 record BLOCK_ID = 0x304 (the 0x07 block)");
    let (mo, mc) = (be16(sb, 0x4C) as usize, be16(sb, 0x4E) as usize);
    r.ok("S", (mo, mc) == (0x21C, 25), "BLOCK_MAP descriptor at +0x4C = {0x21C, 25}");
    let mut bm_ok = true;
    let mut bm_types: BTreeSet<u16> = BTreeSet::new();
    for i in 0..mc {
        let o = mo + 16 * i;
        let t = be16(sb, o);
        let idxb = be32(sb, o + 4);
        let (first, last) = (be32(sb, o + 8), be32(sb, o + 12));
        bm_types.insert(t);
        for b in [first, last] {
            match blocks.get(&(b >> 8)) {
                Some(blk) if blk.1 == t && (blk.0 as u32 == (b & 0xFF) || t == 0x12) => {}
                _ => {
                    bm_ok = false;
                    println!("  BLOCK_MAP mismatch {t:#x} {b:#x}");
                }
            }
        }
        if idxb != 0 {
            match blocks.get(&(idxb >> 8)) {
                Some(blk) if blk.1 == 0x08 => {}
                _ => {
                    bm_ok = false;
                    println!("  BLOCK_MAP index is not a 0x08 block {t:#x} {idxb:#x}");
                }
            }
        }
    }
    let mut with_index: Vec<u16> = (0..mc).filter(|i| be32(sb, mo + 16 * i + 4) != 0).map(|i| be16(sb, mo + 16 * i)).collect();
    with_index.sort_unstable();
    let mut want: Vec<u16> = vec![0, 1, 2, 3, 6, 0x14, 0x15, 0x16, 0x1C, 0x1D, 0x1E];
    want.sort_unstable();
    r.ok(
        "S",
        with_index == want,
        format!("BLOCK_MAP index field is non-zero exactly for types 0x00-0x03, 0x06, 0x14-0x16, 0x1C-0x1E: {}", hexlist(with_index.iter().copied())),
    );
    let k = 2e9 / 360.0;
    let bx = |o: usize| [be32(sb, o) as f64 / k - 30.0, be32(sb, o + 4) as f64 / k, be32(sb, o + 8) as f64 / k - 30.0, be32(sb, o + 12) as f64 / k];
    let (a, b) = (bx(0x34), bx(0x50));
    let rd = |v: &[f64; 4]| format!("[{}]", v.iter().map(|x| format!("{:.2}", x)).collect::<Vec<_>>().join(", "));
    println!("INFO coverage A {} B {}", rd(&a), rd(&b));
    let near = |u: &[f64; 4], w: [f64; 4]| u.iter().zip(w).all(|(x, y)| (x - y).abs() < 0.01);
    r.ok("S", near(&a, px.cov_a), format!("coverage box A at +0x34 = SW({}, {}) NE({}, {}) in degrees", px.cov_a[0], px.cov_a[1], px.cov_a[2], px.cov_a[3]));
    r.ok("S", near(&b, px.cov_b), format!("coverage box B at +0x50 = SW({}, {}) NE({}, {}) in degrees", px.cov_b[0], px.cov_b[1], px.cov_b[2], px.cov_b[3]));
    r.ok("S", bm_ok && bm_types.len() == 25, "BLOCK_MAP: 25 types, first/last BLOCK_ID name blocks of that type; index field names a 0x08 block");
    r.ok("S", bm_types.iter().all(|t| types.contains_key(t)), "every BLOCK_MAP type is present on the disc");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(sector: u32, len: u8, t: u16, cf: u8, us: u8) -> Vec<u8> {
        let mut b = vec![0u8; len as usize * SECTOR];
        b[0..4].copy_from_slice(&((sector << 8) | len as u32).to_be_bytes());
        b[4..6].copy_from_slice(&t.to_be_bytes());
        b[6] = cf;
        b[7] = us;
        b
    }

    #[test]
    fn chain_ok_with_root_of_two_sectors() {
        let mut d = block(0, 1, 0x12, 0, 0); // root declares 1, spans 2
        d.extend(vec![0u8; SECTOR]);
        d.extend(block(2, 3, 0x07, 0, 0));
        d.extend(block(5, 1, 0x00, 1, 4));
        let mut m = HashMap::new();
        let c = walk_chain(&d, 0, &mut m);
        assert!(c.error.is_none());
        assert_eq!(c.end, 6);
        assert_eq!(m.len(), 3);
        assert_eq!(m[&2], (3, 0x07, 0, 0));
        assert_eq!(m[&5], (1, 0x00, 1, 4));
    }

    #[test]
    fn chain_stops_on_wrong_sector() {
        let mut d = block(0, 1, 0x12, 0, 0);
        d.extend(vec![0u8; SECTOR]);
        d.extend(block(7, 1, 0x00, 0, 0)); // names sector 7, sits at 2
        let mut m = HashMap::new();
        let c = walk_chain(&d, 0, &mut m);
        assert_eq!(c.end, 2);
        assert_eq!(c.error, Some((2, (7 << 8) | 1, 2)));
    }

    #[test]
    fn chain_db1_uses_window_offset() {
        let d = block(WINDOW as u32, 2, 0x00, 0, 0);
        let mut m = HashMap::new();
        let c = walk_chain(&d, 1, &mut m);
        assert!(c.error.is_none());
        assert_eq!(c.first, Some(((WINDOW as u32) << 8) | 2));
        assert!(m.contains_key(&(WINDOW as u32)));
    }

    #[test]
    fn doc_rst_has_93_distinct_ids() {
        let m: BTreeMap<u16, u16> = DOC_RST.iter().copied().collect();
        assert_eq!(m.len(), 93);
    }
}
