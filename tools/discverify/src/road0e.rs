//! `discverify road-0e-links`: port of evidence/checks/road_0e_links.py. Section 2 of a 0x0E block
//! links a street entry to a run of SECTION_4 records of a type 0x00 tile (03-road-network.md 6.3.1).
use crate::disc::{be16, be32, Disc, Hdr};
use crate::tmcgeom::{calibrate, layout_table, sections, tile_data};
use std::collections::{HashMap, HashSet};

const T_DESC_BASE: u16 = 0x05;
const T_REC_S2_0E: u16 = 0x42;
const T_REC_S4: u16 = 0x08;
const NONE: u16 = 0x7FFF;

/// One record of section 2 of a decoded 0x0E block (`decode_s2_links`).
#[derive(Debug, PartialEq)]
pub struct Link {
    pub tile_block_id: u32,
    pub s4_offset: u16,
    pub s4_count: u16,
    pub even: Option<(u16, u16)>,
    pub odd: Option<(u16, u16)>,
}

fn range(lo: u16, hi: u16) -> Option<(u16, u16)> {
    if lo == NONE && hi == NONE {
        None
    } else {
        Some((lo, hi))
    }
}

/// Section 2 records of a decoded 0x0E block (header included). Stops at the first record that
/// would end past the block, like the Python.
pub fn decode_s2_links(d: &[u8], table: &HashMap<u16, u16>) -> Vec<Link> {
    let base = table[&T_DESC_BASE] as usize;
    let rec = table[&T_REC_S2_0E] as usize;
    let (off, cnt) = (be16(d, base + 8) as usize, be16(d, base + 10) as usize);
    let mut out = Vec::new();
    for i in 0..cnt {
        let b = off + i * rec;
        if b + 24 > d.len() {
            break;
        }
        out.push(Link {
            tile_block_id: be32(d, b + 16),
            s4_offset: be16(d, b + 20),
            s4_count: be16(d, b + 22),
            even: range(be16(d, b + 8), be16(d, b + 10)),
            odd: range(be16(d, b + 12), be16(d, b + 14)),
        });
    }
    out
}

#[derive(Default, Debug, PartialEq)]
pub struct Counts {
    pub blocks: u64,
    pub links: u64,
    pub tile_bad: u64,
    pub s4_bad: u64,
    pub range_bad: u64,
    pub names: u64,
    pub name_bad: u64,
}

impl Counts {
    /// Python's `print(dict)`.
    pub fn repr(&self) -> String {
        format!(
            "{{'blocks': {}, 'links': {}, 'tile_bad': {}, 's4_bad': {}, 'range_bad': {}, 'names': {}, 'name_bad': {}}}",
            self.blocks, self.links, self.tile_bad, self.s4_bad, self.range_bad, self.names, self.name_bad
        )
    }
    pub fn ok(&self) -> bool {
        self.links > 0 && self.tile_bad == 0 && self.s4_bad == 0 && self.range_bad == 0 && self.name_bad == 0
    }
}

/// `S2 +16 -> S4 run` test of the Python: the run lies on record boundaries inside the section.
pub fn s4_run_bad(off: i64, cnt: i64, s4: i64, n4: i64, rec: i64) -> bool {
    (off - s4).rem_euclid(rec) != 0 || off < s4 || (off - s4) / rec + cnt > n4
}

/// Even range lo <= hi and both even, odd range lo <= hi and both odd.
pub fn range_bad(r: Option<(u16, u16)>, parity: u16) -> bool {
    matches!(r, Some((lo, hi)) if !(lo <= hi && lo % 2 == parity && hi % 2 == parity))
}

/// S0 +0 of every record points at a NUL-terminated string inside the block: (names, bad).
pub fn name_checks(d: &[u8], s0: usize, n0: usize) -> (u64, u64) {
    let mut bad = 0;
    for i in 0..n0 {
        let p = be16(d, s0 + 8 * i) as usize;
        if p >= d.len() || !d[p..].contains(&0) {
            bad += 1;
        }
    }
    (n0 as u64, bad)
}

pub fn run(path: &str, stride: usize) -> i32 {
    let disc = match Disc::open(path) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    let (table, dbrel) = layout_table(&disc);
    let sb_subrel = be16(disc.raw(0, 2), 0x22);
    let subrel = calibrate(&disc, &table, dbrel, sb_subrel);
    let rec4 = table[&T_REC_S4] as i64;
    let mut tiles: HashSet<u32> = HashSet::new();
    let mut e_blocks: Vec<u32> = Vec::new();
    disc.walk_strict(|v, h: &Hdr| {
        if h.btype == 0x00 {
            tiles.insert(((v as u32) << 8) | (h.bid & 0xFF));
        } else if h.btype == 0x0E {
            e_blocks.push(v as u32);
        }
    });
    let mut s4cache: HashMap<u32, (i64, i64)> = HashMap::new();
    let mut c = Counts::default();
    let mut skipped = 0u64;
    for &sector in e_blocks.iter().step_by(stride.max(1)) {
        let cf = disc.raw(sector as usize, 1)[6];
        let (_, data) = tile_data(&disc, sector, &table, dbrel, subrel);
        let Some(d) = data else {
            skipped += 1;
            continue;
        };
        c.blocks += 1;
        for r in decode_s2_links(&d, &table) {
            c.links += 1;
            let bid = r.tile_block_id;
            if !tiles.contains(&bid) {
                c.tile_bad += 1;
                continue;
            }
            let &mut (s4, n4) = s4cache.entry(bid).or_insert_with(|| {
                let (_, td) = tile_data(&disc, bid >> 8, &table, dbrel, subrel);
                let td = td.expect("tile block has no decoded data");
                let (s, n) = sections(&td, &table)[4];
                (s as i64, n as i64)
            });
            if s4_run_bad(r.s4_offset as i64, r.s4_count as i64, s4, n4, rec4) {
                c.s4_bad += 1;
            }
            for (rg, par) in [(r.even, 0), (r.odd, 1)] {
                if range_bad(rg, par) {
                    c.range_bad += 1;
                }
            }
        }
        if cf != 1 {
            let (s0, n0) = sections(&d, &table)[0];
            let (n, bad) = name_checks(&d, s0, n0);
            c.names += n;
            c.name_bad += bad;
        }
    }
    if skipped > 0 {
        eprintln!("note: {skipped} 0x0E block(s) without decoded data were skipped");
    }
    println!("{}", c.repr());
    let ok = c.ok();
    println!("{}", if ok { "PASS" } else { "FAIL" });
    if ok { 0 } else { 1 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> HashMap<u16, u16> {
        HashMap::from([(T_DESC_BASE, 8), (T_REC_S2_0E, 24), (T_REC_S4, 0x20)])
    }

    #[test]
    fn s2_links_are_decoded_and_none_pairs_dropped() {
        let mut d = vec![0u8; 80 + 2 * 24];
        d[8 + 8..8 + 10].copy_from_slice(&80u16.to_be_bytes()); // S2 offset
        d[8 + 10..8 + 12].copy_from_slice(&2u16.to_be_bytes()); // two records
        let r0 = 80;
        d[r0 + 8..r0 + 16].copy_from_slice(&[0, 2, 0, 10, 0x7F, 0xFF, 0x7F, 0xFF]); // even 2..10, odd none
        d[r0 + 16..r0 + 20].copy_from_slice(&0x0001_2345u32.to_be_bytes());
        d[r0 + 20..r0 + 24].copy_from_slice(&[0x00, 0x40, 0x00, 0x03]);
        let l = decode_s2_links(&d, &table());
        assert_eq!(l.len(), 2);
        assert_eq!(l[0], Link { tile_block_id: 0x12345, s4_offset: 0x40, s4_count: 3, even: Some((2, 10)), odd: None });
    }

    #[test]
    fn s2_links_stop_at_a_truncated_record() {
        let mut d = vec![0u8; 80 + 24 + 10];
        d[8 + 8..8 + 10].copy_from_slice(&80u16.to_be_bytes());
        d[8 + 10..8 + 12].copy_from_slice(&2u16.to_be_bytes());
        assert_eq!(decode_s2_links(&d, &table()).len(), 1);
    }

    #[test]
    fn s4_run_must_sit_on_record_boundaries_inside_the_section() {
        // section at 100, 5 records of 0x20
        assert!(!s4_run_bad(100 + 0x40, 3, 100, 5, 0x20));
        assert!(s4_run_bad(100 + 0x40, 4, 100, 5, 0x20)); // runs past the end
        assert!(s4_run_bad(100 + 0x41, 1, 100, 5, 0x20)); // off the grid
        assert!(s4_run_bad(90, 1, 100, 5, 0x20)); // before the section
    }

    #[test]
    fn range_parity_rules() {
        assert!(!range_bad(None, 0));
        assert!(!range_bad(Some((2, 10)), 0));
        assert!(range_bad(Some((10, 2)), 0));
        assert!(range_bad(Some((2, 11)), 0));
        assert!(!range_bad(Some((1, 11)), 1));
        assert!(range_bad(Some((2, 11)), 1));
    }

    #[test]
    fn name_pointers_need_a_nul_inside_the_block() {
        let mut d = vec![0u8; 64];
        d[16..20].copy_from_slice(b"abcd"); // NUL follows (the rest is zero)
        d[0..2].copy_from_slice(&16u16.to_be_bytes());
        d[8..10].copy_from_slice(&200u16.to_be_bytes()); // past the block
        assert_eq!(name_checks(&d, 0, 2), (2, 1));
        let tail = [b'a'; 16];
        assert_eq!(name_checks(&[&[0u8, 8], &tail[..]].concat(), 0, 1), (1, 1)); // no NUL at all
    }

    #[test]
    fn counts_print_like_a_python_dict_and_gate_on_links() {
        let mut c = Counts::default();
        assert!(!c.ok());
        c.links = 3;
        assert!(c.ok());
        assert_eq!(c.repr(), "{'blocks': 0, 'links': 3, 'tile_bad': 0, 's4_bad': 0, 'range_bad': 0, 'names': 0, 'name_bad': 0}");
        c.s4_bad = 1;
        assert!(!c.ok());
    }
}
