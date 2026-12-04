//! `discverify editions A B`: what differs between two editions of the same DB-REL, for the superblock and
//! the 0x07 block, and which block types each disc carries (registry ARCH-0066..ARCH-0068;
//! docs/carindb/01-architecture.md §4.2).
//!
//! A is the older disc (DVD 21708, 2015), B the newer one (DVD 21734, 2019). The command asserts what the
//! two discs have in common (so a writer can copy it) and what differs (so a writer must regenerate it).
use crate::disc::{be16, be32, cstr, Disc, Report};
use std::collections::{BTreeMap, BTreeSet};

/// 0x07 `+0x164` trailer: 16 bytes after the 12 layer records.
const TRAILER: usize = 0x164;
const LAYERS: usize = 0x14;
const LAYER_SIZE: usize = 28;

/// The parts of a 0x07 block this command compares.
struct B07 {
    d: Vec<u8>,
    /// descriptor entries 0..2 as (offset, count)
    desc: [(usize, usize); 3],
}

fn load_07(disc: &Disc, r: &mut Report, tag: &str) -> Option<(B07, Vec<u8>)> {
    let sb = disc.raw(0, 2).to_vec();
    let bid = be32(&sb, 0x60);
    let (t, _, d) = disc.decode(bid);
    if !r.ok(tag, t == 0x07 && d.is_some(), format!("superblock S0 names block {bid:#x}: type {t:#x}, decodable")) {
        return None;
    }
    let d = d?;
    let desc = [0, 1, 2].map(|k| (be16(&d, 8 + 4 * k) as usize, be16(&d, 10 + 4 * k) as usize));
    Some((B07 { d, desc }, sb))
}

/// S1 record (stride 20) fields that identify a TMC table: country and the string of its name.
#[derive(Debug, PartialEq, Eq, Clone)]
pub struct Tmc {
    pub country: u16,
    pub name: String,
    /// the 20 bytes of the record
    pub rec: Vec<u8>,
}

fn s1_records(b: &B07) -> Vec<(u32, Tmc)> {
    let (o1, n1) = b.desc[1];
    (0..n1)
        .map(|i| {
            let r = &b.d[o1 + 20 * i..o1 + 20 * (i + 1)];
            let name_off = be16(r, 8) as usize;
            (be32(r, 0), Tmc { country: be16(r, 12), name: cstr(&b.d, name_off), rec: r.to_vec() })
        })
        .collect()
}

/// Record offsets that carry data other than the table's identity: everything but the BLOCK_ID (+0x00..+0x03),
/// the name offset (+0x08, +0x09) and the pointer into the COUNTRY_ID array (+0x10, +0x11).
pub fn payload_diff(a: &[u8], b: &[u8]) -> Vec<usize> {
    diff_positions(a, b).into_iter().filter(|i| !matches!(i, 0..=3 | 8 | 9 | 16 | 17)).collect()
}

/// The two-bit "yes / no / not stated" fields of the trailer as rpmod 0x1774f0 reads them (registry FW-0066):
/// 1 -> 1, 2 -> 0, 0 and 3 -> 2. Returns (byte of the record rpmod fills, value) in the order of rpmod's reads.
pub fn trailer_flags(t: &[u8]) -> Vec<(u8, u8)> {
    let tri = |v: u16| match v & 3 {
        1 => 1,
        2 => 0,
        _ => 2,
    };
    let (w0, w1, w2) = (be16(t, 0), be16(t, 2), be16(t, 8));
    vec![
        (7, (w0 & 1) as u8),
        (5, tri(w0 >> 2)),
        (4, tri(w0 >> 4)),
        (8, tri(w0 >> 6)),
        (9, tri(w0 >> 8)),
        (0xA, tri(w0 >> 10)),
        (0xB, tri(w1 >> 10)),
        (0xC, tri(w1 >> 12)),
        (0x11, tri(w1 >> 14)),
        (0xF, tri(w2)),
        (0x10, tri(w2 >> 2)),
    ]
}

/// Positions at which two equally long byte strings differ.
pub fn diff_positions(a: &[u8], b: &[u8]) -> Vec<usize> {
    (0..a.len().min(b.len())).filter(|&i| a[i] != b[i]).collect()
}

fn type_counts(disc: &Disc) -> BTreeMap<u16, usize> {
    let mut m = BTreeMap::new();
    disc.walk_loose(|_, h| *m.entry(h.btype).or_insert(0) += 1);
    m
}

pub fn run(a_path: &str, b_path: &str) -> i32 {
    let open = |p: &str| match Disc::open(p) {
        Ok(d) => Some(d),
        Err(e) => {
            eprintln!("{e}");
            None
        }
    };
    let (Some(da), Some(db)) = (open(a_path), open(b_path)) else { return 2 };
    let mut r = Report::default();
    let (Some((a, sa)), Some((b, sb))) = (load_07(&da, &mut r, "S"), load_07(&db, &mut r, "S")) else { return r.summary() };

    // ---- superblock
    r.ok("S", be32(&sa, 0x60) == be32(&sb, 0x60), "both superblocks name the same 0x07 BLOCK_ID (+0x60)");
    r.ok("S", sa[0xA6..0x21A] == sb[0xA6..0x21A], "RECORD_SIZE_TABLE (+0xA6..+0x219) is identical");
    let words: Vec<usize> = (0..sa.len() / 4).filter(|&i| sa[4 * i..4 * i + 4] != sb[4 * i..4 * i + 4]).map(|i| 4 * i).collect();
    println!("INFO superblock words that differ: {words:x?}");

    // ---- 0x07 block layout
    r.ok("B", a.d.len() == b.d.len(), format!("both 0x07 blocks are {} bytes", a.d.len()));
    r.ok("B", a.desc == b.desc, format!("descriptor entries are identical: {:x?}", a.desc));
    let (o2, n2) = a.desc[2];
    let names = (0..a.desc[0].1).map(|i| be16(&a.d, a.desc[0].0 + 6 * i + 2) as usize).min().unwrap_or(0);
    r.ok("B", o2 + 22 * n2 == names, format!("entry 2 ends at the first SECTION_0 name offset {names:#x}"));

    // ---- layer directory
    let rec = |x: &B07, i: usize| x.d[LAYERS + LAYER_SIZE * i..LAYERS + LAYER_SIZE * (i + 1)].to_vec();
    let ids: Vec<(u32, u32)> = (0..12).map(|i| (be32(&rec(&a, i), 0), be32(&rec(&b, i), 0))).collect();
    r.ok("L", ids.iter().all(|(x, y)| x != y), "the BLOCK_ID of all 12 layer records differs");
    r.ok("L", (0..12).all(|i| rec(&a, i)[4..] == rec(&b, i)[4..]), "root square and the four parameters of all 12 layer records (+0x04..+0x1B) are identical");
    println!("INFO layer BLOCK_IDs A {:x?}", ids.iter().map(|p| p.0).collect::<Vec<_>>());
    println!("INFO layer BLOCK_IDs B {:x?}", ids.iter().map(|p| p.1).collect::<Vec<_>>());

    // ---- trailer
    let (ta, tb) = (&a.d[TRAILER..TRAILER + 16], &b.d[TRAILER..TRAILER + 16]);
    let dp = diff_positions(ta, tb);
    let x = be16(ta, 2) ^ be16(tb, 2);
    r.ok("T", dp == [2], format!("the 16-byte trailers differ in one byte only, at +{:#x}: A {} B {}", TRAILER + 2, hex(ta), hex(tb)));
    r.ok("T", x == 0x0300, format!("the u16 at +{:#x} differs in bits 8 and 9 only (xor {x:#06x}): A {:#06x} B {:#06x}", TRAILER + 2, be16(ta, 2), be16(tb, 2)));

    let (fa, fb) = (trailer_flags(ta), trailer_flags(tb));
    println!("INFO trailer fields read by rpmod 0x1774f0 (record byte, value): {fa:x?}");
    let want: Vec<(u8, u8)> = vec![(7, 1), (5, 1), (4, 1), (8, 1), (9, 1), (0xA, 0), (0xB, 1), (0xC, 1), (0x11, 1), (0xF, 0), (0x10, 1)];
    r.ok("T", fa == fb && fa == want, "decoded with the bit map of rpmod 0x1774f0, both trailers give the same 11 field values");
    r.ok("T", be32(ta, 4) == 0 && be32(tb, 4) == 0, "the u32 at +0x168 (a BLOCK_ID read by rpmod 0x176774 from DB-REL 26) is 0 on both discs");
    r.ok("T", be16(ta, 12) == 0x07D6 && be16(tb, 12) == 0x07D6 && cstr(&a.d, 0x7D6) == "\u{1}qxs", "the u16 at +0x170 is 0x07d6 on both discs and points at the string \"\\x01qxs\"");

    // ---- SECTION_0
    let s0 = |x: &B07| -> Vec<(u16, u16, u16)> { (0..x.desc[0].1).map(|i| (be16(&x.d, x.desc[0].0 + 6 * i), be16(&x.d, x.desc[0].0 + 6 * i + 2), be16(&x.d, x.desc[0].0 + 6 * i + 4))).collect() };
    let (c, d) = (s0(&a), s0(&b));
    let moved: Vec<usize> = (0..c.len()).filter(|&i| c[i] != d[i]).collect();
    r.ok("S0", moved.len() == 1 && c[moved[0]].1 == d[moved[0]].1, format!("SECTION_0 differs in {} of {} records, in the category code only: {:?}", moved.len(), c.len(), moved.iter().map(|&i| (i, c[i].0, d[i].0)).collect::<Vec<_>>()));

    // ---- SECTION_1
    let (e, f) = (s1_records(&a), s1_records(&b));
    let by = |v: &[(u32, Tmc)]| -> BTreeMap<u16, (u32, Tmc)> { v.iter().map(|(i, t)| (t.country, (*i, t.clone()))).collect() };
    let (ma, mb) = (by(&e), by(&f));
    r.ok("S1", ma.len() == 13 && ma.keys().eq(mb.keys()), format!("SECTION_1 lists the same {} COUNTRY_IDs on both discs", ma.len()));
    let same_name = ma.iter().all(|(k, v)| mb.get(k).map(|w| w.1.name == v.1.name).unwrap_or(false));
    r.ok("S1", same_name, "every country has the same table name string on both discs");
    let moved: Vec<(u16, Vec<usize>)> = ma.iter().filter_map(|(k, v)| Some((*k, payload_diff(&v.1.rec, &mb.get(k)?.1.rec))).filter(|p| !p.1.is_empty())).collect();
    r.ok("S1", moved.len() == 1 && moved[0].0 == 0xDF && moved[0].1 == [6, 7], format!("apart from BLOCK_ID, name offset and array pointer, only the record of COUNTRY_ID 0xdf differs, at +0x06/+0x07: {moved:x?}"));
    if let (Some(x), Some(y)) = (ma.get(&0xDF), mb.get(&0xDF)) {
        println!("INFO COUNTRY_ID 0xdf +0x06: A {} B {}", be16(&x.1.rec, 6), be16(&y.1.rec, 6));
    }
    r.ok("S1", ma.iter().all(|(k, v)| mb.get(k).map(|w| w.0 != v.0).unwrap_or(false)), "per country, the table BLOCK_ID differs");
    r.ok("S1", e.iter().map(|x| x.1.country).collect::<Vec<_>>() != f.iter().map(|x| x.1.country).collect::<Vec<_>>(), "the order of the 13 records differs");
    // the u16 array behind the records is the list of the 13 COUNTRY_IDs in record order
    let arr = |x: &B07| -> Vec<u16> { (0..13).map(|i| be16(&x.d, x.desc[1].0 + 20 * 13 + 2 * i)).collect() };
    let order = |v: &[(u32, Tmc)]| v.iter().map(|x| x.1.country).collect::<Vec<_>>();
    r.ok("S1", arr(&a) == order(&e) && arr(&b) == order(&f), "the 13 u16 after SECTION_1 (+0x368..) are the COUNTRY_IDs in record order, on both discs");

    // ---- strings behind S1 and the trailer
    let tail = |x: &B07| -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        let mut i = names;
        while i < x.d.len() {
            let n = x.d[i..].iter().position(|&c| c == 0).unwrap_or(x.d.len() - i);
            out.insert(x.d[i..i + n].iter().map(|&c| c as char).collect());
            i += n + 1;
        }
        out
    };
    let (sta, stb) = (tail(&a), tail(&b));
    println!("INFO strings after {names:#x}: A {sta:?}");
    println!("INFO strings after {names:#x}: B {stb:?}");
    r.ok("N", sta == stb, "the set of strings after SECTION_2 is the same on both discs");

    // ---- block types
    let (ca, cb) = (type_counts(&da), type_counts(&db));
    for t in ca.keys().chain(cb.keys()).collect::<BTreeSet<_>>() {
        println!("INFO type {t:#04x}: A {:>8} B {:>8}", ca.get(t).unwrap_or(&0), cb.get(t).unwrap_or(&0));
    }
    r.ok("K", ca.keys().eq(cb.keys()), format!("both discs carry the same {} block types", ca.len()));
    let (na, nb) = (ca.values().sum::<usize>(), cb.values().sum::<usize>());
    r.ok("K", (na, nb) == (315_095, 365_339), format!("block counts: A {na}, B {nb} (want 315095 and 365339)"));
    r.summary()
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trailer_flags_follow_the_two_bit_rule() {
        let mut t = [0u8; 16];
        t[0] = 0x99;
        t[1] = 0x55;
        t[8] = 0xA6;
        t[9] = 0xA6;
        let f: std::collections::HashMap<u8, u8> = trailer_flags(&t).into_iter().collect();
        assert_eq!((f[&7], f[&0xA], f[&0xF], f[&0x10]), (1, 0, 0, 1));
        assert_eq!(f[&0xB], 2); // w1 = 0: field 0 is "not stated"
    }

    #[test]
    fn payload_diff_ignores_identity_bytes() {
        let a = [0u8; 20];
        let mut b = a;
        b[0] = 1;
        b[9] = 1;
        b[17] = 1;
        assert!(payload_diff(&a, &b).is_empty());
        b[6] = 1;
        assert_eq!(payload_diff(&a, &b), vec![6]);
    }

    #[test]
    fn diff_positions_lists_every_difference() {
        assert_eq!(diff_positions(&[1, 2, 3, 4], &[1, 9, 3, 8]), vec![1, 3]);
        assert!(diff_positions(&[1, 2], &[1, 2]).is_empty());
    }
}
