//! `discverify country-s2`: SECTION_2 of the 0x07 block against the 0x0A country records
//! (registry ARCH-0063..ARCH-0065; docs/carindb/01-architecture.md §4.2 and §4.4).
//!
//! S2 is 43 records of RECORD_SIZE_TABLE[0x9D] = 22 bytes at the descriptor entry 2 of the 0x07
//! block: `u16 COUNTRY_ID, 3 x u16 (500, 300, 1000), u16 0xF401 (500 byte-swapped), u16 LEFT_HAND,
//! u16 flag, u16 0xFFFF, 3 x u16 0`. Every field that repeats a 0x0A field must agree with it.
use crate::disc::{be16, be32, Disc, Report};
use std::collections::{BTreeMap, BTreeSet};

/// RECORD_SIZE_TABLE section type of the 0x07 SECTION_2 records.
const S2_SIZE_TYPE: u16 = 0x9D;
/// COUNTRY_ID of the pseudo-country "europe", present in 0x0A only.
const EUROPE: u16 = 0x400;

/// One S2 record as eleven big-endian u16.
type S2Rec = [u16; 11];

/// The fields of a 0x0A country record that S2 repeats.
#[derive(Clone, Debug, PartialEq)]
pub struct CountryRec {
    pub consts: [u16; 4], // +0x1C
    pub left_hand: u16,   // +0x24
    pub flag: u16,        // +0x26 (UNKNOWN in the docs)
}

/// Compare every S2 record with the 0x0A records of the same COUNTRY_ID. Returns one message per
/// mismatching field (empty = all agree) and the number of (S2, 0x0A) pairs compared.
pub fn compare(s2: &[S2Rec], a0: &BTreeMap<u16, Vec<CountryRec>>) -> (Vec<String>, usize) {
    let mut bad = Vec::new();
    let mut pairs = 0;
    for r in s2 {
        for c in a0.get(&r[0]).map(|v| v.as_slice()).unwrap_or(&[]) {
            pairs += 1;
            let id = r[0];
            if r[5] != c.left_hand {
                bad.push(format!("id {id:#x}: S2 +0x0A = {} but 0x0A LEFT_HAND = {}", r[5], c.left_hand));
            }
            if r[6] != c.flag {
                bad.push(format!("id {id:#x}: S2 +0x0C = {} but 0x0A +0x26 = {}", r[6], c.flag));
            }
            if r[1..4] != c.consts[..3] {
                bad.push(format!("id {id:#x}: S2 constants {:?} but 0x0A {:?}", &r[1..4], &c.consts[..3]));
            }
            if r[4].swap_bytes() != c.consts[3] {
                bad.push(format!("id {id:#x}: S2 +0x08 = {:#06x} is not the byte swap of 0x0A +0x22 = {}", r[4], c.consts[3]));
            }
        }
    }
    (bad, pairs)
}

/// S2 records of the disc, after checking the layout assertions. None if S2 cannot be located.
fn read_s2(disc: &Disc, r: &mut Report) -> Option<Vec<S2Rec>> {
    let sb = disc.raw(0, 2);
    let size = (0..93).map(|i| (be16(sb, 0xA6 + 4 * i), be16(sb, 0xA8 + 4 * i))).find(|(t, _)| *t == S2_SIZE_TYPE).map(|(_, s)| s as usize);
    if !r.ok("S2", size == Some(22), format!("RECORD_SIZE_TABLE type {S2_SIZE_TYPE:#x} = {size:?} bytes (want 22)")) {
        return None;
    }
    let bid = be32(sb, 0x60);
    let (t, _, d) = disc.decode(bid);
    if !r.ok("S2", t == 0x07 && d.is_some(), format!("superblock S0 names block {bid:#x}: type {t:#x}, decodable")) {
        return None;
    }
    let d = d?;
    let (off, n) = (be16(&d, 0x10) as usize, be16(&d, 0x12) as usize);
    let (s0_off, s0_n) = (be16(&d, 8) as usize, be16(&d, 10) as usize);
    let names = (0..s0_n).map(|i| be16(&d, s0_off + 6 * i + 2) as usize).min().unwrap_or(0);
    r.ok("S2", off + n * 22 == names, format!("entry 2 = {{{off:#x}, {n}}}: {n} x 22 bytes end at {:#x}, the first SECTION_0 name offset is {names:#x}", off + n * 22));
    let recs: Vec<S2Rec> = (0..n)
        .map(|i| {
            let mut x = [0u16; 11];
            for (k, v) in x.iter_mut().enumerate() {
                *v = be16(&d, off + 22 * i + 2 * k);
            }
            x
        })
        .collect();
    r.ok("S2", recs.iter().all(|x| x[7] == 0xFFFF && x[8..] == [0, 0, 0]), "+0x0E = 0xFFFF and +0x10..+0x15 = 0 in every record");
    r.ok("S2", recs.iter().all(|x| x[5] <= 1 && x[6] <= 1), "+0x0A and +0x0C are 0 or 1 in every record");
    let ids: BTreeSet<u16> = recs.iter().map(|x| x[0]).collect();
    r.ok("S2", ids.len() == recs.len(), format!("the {} COUNTRY_IDs are unique", recs.len()));
    Some(recs)
}

/// COUNTRY_ID -> 0x0A records (one per 0x0A block that lists the country).
fn read_0a(disc: &Disc) -> (BTreeMap<u16, Vec<CountryRec>>, usize) {
    let mut bids = Vec::new();
    disc.walk_loose(|_, h| {
        if h.btype == 0x0A {
            bids.push(h.bid);
        }
    });
    let mut out: BTreeMap<u16, Vec<CountryRec>> = BTreeMap::new();
    for &bid in &bids {
        let (_, _, d) = disc.decode(bid);
        let d = d.expect("0x0A block is not CF 0/2");
        let (o0, n0) = (be16(&d, 8) as usize, be16(&d, 10) as usize);
        for i in 0..n0 {
            let rec = be32(&d, o0 + 8 * i + 4) as usize;
            assert!(rec + 0x2A <= d.len(), "country record outside block {bid:#x}");
            let consts = [be16(&d, rec + 0x1C), be16(&d, rec + 0x1E), be16(&d, rec + 0x20), be16(&d, rec + 0x22)];
            out.entry(be16(&d, rec + 0x28)).or_default().push(CountryRec { consts, left_hand: be16(&d, rec + 0x24), flag: be16(&d, rec + 0x26) });
        }
    }
    (out, bids.len())
}

pub fn run(path: &str, vs: Option<&str>) -> i32 {
    let open = |p: &str| match Disc::open(p) {
        Ok(d) => Some(d),
        Err(e) => {
            eprintln!("{e}");
            None
        }
    };
    let Some(disc) = open(path) else { return 2 };
    let mut r = Report::default();
    let Some(s2) = read_s2(&disc, &mut r) else { return r.summary() };
    let (a0, nblocks) = read_0a(&disc);
    let n_rec: usize = a0.values().map(Vec::len).sum();
    println!("INFO {nblocks} 0x0A blocks, {} distinct COUNTRY_IDs, {n_rec} country records", a0.len());

    let missing: Vec<u16> = s2.iter().map(|x| x[0]).filter(|id| !a0.contains_key(id)).collect();
    r.ok("A0", missing.is_empty(), format!("every S2 COUNTRY_ID is listed in 0x0A (missing: {missing:x?})"));
    let s2_ids: BTreeSet<u16> = s2.iter().map(|x| x[0]).collect();
    let only_a0: Vec<u16> = a0.keys().copied().filter(|id| !s2_ids.contains(id)).collect();
    r.ok("A0", only_a0 == [EUROPE], format!("the only 0x0A COUNTRY_ID absent from S2 is {EUROPE:#x} (europe): {only_a0:x?}"));
    let (bad, pairs) = compare(&s2, &a0);
    for m in &bad {
        println!("INFO {m}");
    }
    r.ok("A0", bad.is_empty() && pairs > 0, format!("{pairs} (S2, 0x0A) pairs agree on COUNTRY_ID constants, +0x0A = LEFT_HAND (+0x24), +0x0C = +0x26"));
    println!("INFO S2 order {:x?}", s2.iter().map(|x| x[0]).collect::<Vec<_>>());

    if let Some(other) = vs {
        let Some(disc2) = open(other) else { return 2 };
        let Some(s2b) = read_s2(&disc2, &mut r) else { return r.summary() };
        let (ma, mb): (BTreeMap<u16, S2Rec>, BTreeMap<u16, S2Rec>) = (s2.iter().map(|x| (x[0], *x)).collect(), s2b.iter().map(|x| (x[0], *x)).collect());
        r.ok("VS", ma == mb, format!("both discs have the same COUNTRY_IDs and identical field values ({} vs {} records)", ma.len(), mb.len()));
        let moved = s2.iter().zip(&s2b).filter(|(a, b)| a[0] != b[0]).count();
        r.ok("VS", moved > 0, format!("the record order differs in {moved} of {} positions", s2.len().min(s2b.len())));
    }
    r.summary()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s2(id: u16, left: u16, flag: u16) -> S2Rec {
        [id, 500, 300, 1000, 0xF401, left, flag, 0xFFFF, 0, 0, 0]
    }
    fn a0(left: u16, flag: u16) -> BTreeMap<u16, Vec<CountryRec>> {
        let mut m = BTreeMap::new();
        m.entry(0xDF).or_insert_with(Vec::new).push(CountryRec { consts: [500, 300, 1000, 500], left_hand: left, flag });
        m
    }

    #[test]
    fn matching_records_have_no_mismatch() {
        let (bad, pairs) = compare(&[s2(0xDF, 1, 0)], &a0(1, 0));
        assert!(bad.is_empty(), "{bad:?}");
        assert_eq!(pairs, 1);
    }

    #[test]
    fn each_field_is_compared_separately() {
        assert_eq!(compare(&[s2(0xDF, 0, 0)], &a0(1, 0)).0.len(), 1);
        assert_eq!(compare(&[s2(0xDF, 1, 1)], &a0(1, 0)).0.len(), 1);
        let mut r = s2(0xDF, 1, 0);
        r[4] = 500; // not byte-swapped
        assert_eq!(compare(&[r], &a0(1, 0)).0.len(), 1);
    }

    #[test]
    fn ids_without_a_0a_record_are_not_paired() {
        assert_eq!(compare(&[s2(0x02, 0, 0)], &a0(1, 0)), (vec![], 0));
    }
}
