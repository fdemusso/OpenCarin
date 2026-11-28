//! `discverify house-numbers`: port of evidence/checks/assert_house_numbers.py together with the
//! script it wraps, tools/verify/check_house_numbers.py (03-road-network.md 6.4). The Python
//! wrapper parses the printed numbers with regular expressions; here the same numbers are
//! computed and tested directly, and the same lines are printed.
use crate::disc::{be16, be32, inflate, Disc};
use crate::pyrandom::PyRandom;
use crate::road0e::decode_s2_links;
use crate::tmcgeom::{calibrate, layout_table, tile_data};
use std::collections::{BTreeMap, HashMap, HashSet};

const NONE: u16 = 0x7FFF;
const REC_SIZE: usize = 10;
const SCHEME_MIXED: u16 = 1;

pub type Range = Option<(i64, i64)>;

/// One 0x04 record: the two sides of the segment and the numbering scheme f4.
#[derive(Clone, Debug, PartialEq)]
pub struct Seg {
    pub side_a: Range,
    pub side_b: Range,
    pub scheme: u16,
}

fn side(a: u16, b: u16) -> Range {
    if a == NONE && b == NONE {
        return None;
    }
    // one missing end defaults to the other
    Some((if a == NONE { b } else { a } as i64, if b == NONE { a } else { b } as i64))
}

/// Records of a decoded 0x04 block (`segment_house_numbers`); stops at the first record that
/// would end past the block.
pub fn segments(d: &[u8]) -> Vec<Seg> {
    let (off, cnt) = (be16(d, 8) as usize, be16(d, 10) as usize);
    let mut out = Vec::new();
    for i in 0..cnt {
        let p = off + REC_SIZE * i;
        if p + REC_SIZE > d.len() {
            break;
        }
        let f: Vec<u16> = (0..5).map(|k| be16(d, p + 2 * k)).collect();
        out.push(Seg { side_a: side(f[0], f[2]), side_b: side(f[1], f[3]), scheme: f[4] });
    }
    out
}

/// Python slice `records[start:start+count]` bounds for a list of length `len`.
fn py_slice(len: usize, start: i64, count: i64) -> (usize, usize) {
    let norm = |i: i64| -> usize {
        let i = if i < 0 { i + len as i64 } else { i };
        i.clamp(0, len as i64) as usize
    };
    let (s, e) = (norm(start), norm(start + count));
    (s, e.max(s))
}

/// (even, odd) ranges of segments start..start+count-1 (`run_envelope`).
pub fn run_envelope(recs: &[Seg], start: i64, count: i64) -> (Range, Range) {
    let (s, e) = py_slice(recs.len(), start, count);
    let (mut ev, mut od): (Vec<i64>, Vec<i64>) = (Vec::new(), Vec::new());
    for r in &recs[s..e] {
        for sd in [r.side_a, r.side_b].into_iter().flatten() {
            let (lo, hi) = (sd.0.min(sd.1), sd.0.max(sd.1));
            if r.scheme == SCHEME_MIXED {
                let (e_lo, e_hi) = (lo + lo % 2, hi - hi % 2);
                let (o_lo, o_hi) = (lo + 1 - lo % 2, hi - 1 + hi % 2);
                if e_lo <= e_hi {
                    ev.extend([e_lo, e_hi]);
                }
                if o_lo <= o_hi {
                    od.extend([o_lo, o_hi]);
                }
            } else if lo % 2 == 0 {
                ev.extend([lo, hi]);
            } else {
                od.extend([lo, hi]);
            }
        }
    }
    let mm = |v: &Vec<i64>| if v.is_empty() { None } else { Some((*v.iter().min().unwrap(), *v.iter().max().unwrap())) };
    (mm(&ev), mm(&od))
}

/// Header + descriptors of a block without running the CF=1 decoder (CF=1 copies the prologue
/// verbatim): the first sector, or the inflated block for CF=2.
fn payload_head(disc: &Disc, bid: u32) -> Vec<u8> {
    let (sec, ln) = ((bid >> 8) as usize, (bid & 0xFF) as usize);
    let head = disc.raw(sec, 1);
    if head[6] == 2 {
        let raw = disc.raw(sec, ln);
        let mut body = Vec::new();
        assert!(inflate(raw, &mut body), "zlib error in block {bid:#x}");
        let mut d = raw[..8].to_vec();
        d.extend(body);
        return d;
    }
    head.to_vec()
}

/// What the wrapper tests, collected from one pass.
#[derive(Default)]
pub struct Findings {
    pub n04: usize,
    pub service_tile: usize,
    pub not_tile: usize,
    pub duplicate: usize,
    pub fields: BTreeMap<(u16, &'static str), u64>,
    pub count_true: u64,
    pub count_false: u64,
    /// insertion-ordered counter of the 0x0E vs 0x04 comparison
    pub res: Vec<(&'static str, u64)>,
}

impl Findings {
    fn bump(&mut self, key: &'static str) {
        match self.res.iter_mut().find(|(k, _)| *k == key) {
            Some(e) => e.1 += 1,
            None => self.res.push((key, 1)),
        }
    }
    fn count(&self, key: &str) -> u64 {
        self.res.iter().find(|(k, _)| *k == key).map_or(0, |e| e.1)
    }
}

/// Python's `f"{x:.1%}"`.
fn pct(x: f64) -> String {
    format!("{:.1}%", x * 100.0)
}

/// The assertions of assert_house_numbers.py, one message per failed assertion.
pub fn problems(f: &Findings) -> Vec<&'static str> {
    let mut p = Vec::new();
    // the printed layout dict only matches the wrapper's pattern when every block is a tile
    if f.n04 == 0 || f.not_tile > 0 || f.service_tile != f.n04 || f.duplicate > 0 {
        p.push("0x04 -> 0x00 tile link or duplicate tile");
    }
    if f.count_false > 0 || f.count_true == 0 {
        p.push("record count differs from the tile S4 count");
    }
    if f.fields.keys().any(|k| k.0 > 2) {
        p.push("f4 outside 0..2");
    }
    if f.fields.iter().any(|(k, n)| k.0 == 0 && k.1 != "empty" && *n > 0) {
        p.push("f4 = 0 record with numbers");
    }
    let (m, d) = (f.count("match"), f.count("differ"));
    if (m as f64) < 0.98 * (m + d) as f64 {
        p.push("0x0E range vs 0x04 envelope agreement below 98%");
    }
    p
}

fn load_segments(disc: &Disc, table: &HashMap<u16, u16>, dbrel: u16, subrel: u16, sector: u32) -> Vec<Seg> {
    segments(&tile_data(disc, sector, table, dbrel, subrel).1.expect("0x04 block has no decoded data"))
}

pub fn run(path: &str, links: usize, seed: u64) -> i32 {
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
    let s4_rec = table[&0x08] as i64;

    let mut tiles: HashSet<u32> = HashSet::new();
    let (mut b04, mut b0e): (Vec<u32>, Vec<u32>) = (Vec::new(), Vec::new());
    disc.walk_strict(|v, h| match h.btype {
        0x00 => {
            tiles.insert(((v as u32) << 8) | (h.bid & 0xFF));
        }
        0x04 => b04.push(v as u32),
        0x0E => b0e.push(v as u32),
        _ => {}
    });

    let mut f = Findings::default();
    // tile -> sector of its 0x04 block; the records are decoded again when needed (25M records would take over 1 GB)
    let mut by04: HashMap<u32, u32> = HashMap::new();
    let mut seg_cache: HashMap<u32, Vec<Seg>> = HashMap::new();
    for &sector in &b04 {
        let (_, data) = tile_data(&disc, sector, &table, dbrel, subrel);
        let p = data.expect("0x04 block has no decoded data");
        let tile = be32(&p, 0x0C);
        f.n04 += 1;
        if tiles.contains(&tile) {
            f.service_tile += 1;
        } else {
            f.not_tile += 1;
        }
        if by04.contains_key(&tile) {
            f.duplicate += 1;
        }
        by04.insert(tile, sector);
        let (off, cnt) = (be16(&p, 8) as usize, be16(&p, 10) as usize);
        for i in 0..cnt {
            let r: Vec<u16> = (0..5).map(|k| be16(&p, off + 10 * i + 2 * k)).collect();
            let has = r[..4].iter().any(|&v| v != NONE);
            let mixed = [(r[0], r[2]), (r[1], r[3])].iter().any(|&(a, c)| a != NONE && c != NONE && a % 2 != c % 2);
            *f.fields.entry((r[4], if mixed { "mixed" } else if has { "numbers" } else { "empty" })).or_default() += 1;
        }
    }
    // dict(layout) of the Python (key order is that of a clean disc; 'service not a tile' only
    // appears when some 0x04 block links to a non-tile)
    let mut ld: Vec<String> = Vec::new();
    if !b04.is_empty() {
        ld.push(format!("'service = 0x00 tile': {}", f.service_tile));
        ld.push(format!("'duplicate tile': {}", f.duplicate));
        if f.not_tile > 0 {
            ld.push(format!("'service not a tile': {}", f.not_tile));
        }
    }
    println!("0x04 blocks: {} {{{}}}", b04.len(), ld.join(", "));
    println!(
        "f4 x content: [{}]",
        f.fields.iter().map(|((a, k), n)| format!("(({a}, '{k}'), {n})")).collect::<Vec<_>>().join(", ")
    );

    let mut rng = PyRandom::new(seed);
    let mut pop: Vec<u32> = by04.keys().copied().collect();
    pop.sort_unstable();
    assert!(pop.len() >= 200, "Sample larger than population or is negative");
    for tile in rng.sample(&pop, 200) {
        let e4 = be16(&payload_head(&disc, tile), 8 + 16 + 2) as usize;
        let sector = by04[&tile];
        let n = seg_cache.entry(tile).or_insert_with(|| load_segments(&disc, &table, dbrel, subrel, sector)).len();
        if n == e4 {
            f.count_true += 1;
        } else {
            f.count_false += 1;
        }
    }
    let mut cd: Vec<String> = Vec::new();
    // dict(count_ok) lists the keys in the order they first occurred; only the totals matter to the
    // assertion, so print True first when both exist
    if f.count_true > 0 {
        cd.push(format!("True: {}", f.count_true));
    }
    if f.count_false > 0 {
        cd.push(format!("False: {}", f.count_false));
    }
    println!("record count == tile S4 count: {{{}}}", cd.join(", "));

    let mut e4off: HashMap<u32, i64> = HashMap::new();
    assert!(b0e.len() >= links, "Sample larger than population or is negative");
    for s in rng.sample(&b0e, links) {
        let (_, data) = tile_data(&disc, s, &table, dbrel, subrel);
        let Some(d) = data else {
            f.bump("0x0E undecoded");
            continue;
        };
        for link in decode_s2_links(&d, &table) {
            let tile = link.tile_block_id;
            if link.even.is_none() && link.odd.is_none() {
                f.bump("link without numbers");
                continue;
            }
            let Some(&sector) = by04.get(&tile) else {
                f.bump("tile without 0x04");
                continue;
            };
            let recs = seg_cache.entry(tile).or_insert_with(|| load_segments(&disc, &table, dbrel, subrel, sector));
            let e4o = *e4off.entry(tile).or_insert_with(|| be16(&payload_head(&disc, tile), 8 + 16) as i64);
            let i0 = (link.s4_offset as i64 - e4o).div_euclid(s4_rec);
            let got = run_envelope(recs, i0, link.s4_count as i64);
            let want = (link.even.map(|(a, b)| (a as i64, b as i64)), link.odd.map(|(a, b)| (a as i64, b as i64)));
            f.bump(if got == want { "match" } else { "differ" });
        }
    }
    println!(
        "0x0E S2 ranges vs 0x04 envelope: {{{}}}",
        f.res.iter().map(|(k, n)| format!("'{k}': {n}")).collect::<Vec<_>>().join(", ")
    );
    let (m, df) = (f.count("match"), f.count("differ"));
    let n = m + df;
    println!("agreement: {m}/{n} = {}", pct(m as f64 / n.max(1) as f64));
    let p = problems(&f);
    if p.is_empty() {
        println!("PASS");
        0
    } else {
        println!("PROBLEMS: [{}]", p.iter().map(|s| format!("'{s}'")).collect::<Vec<_>>().join(", "));
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(a: Range, b: Range, scheme: u16) -> Seg {
        Seg { side_a: a, side_b: b, scheme }
    }

    #[test]
    fn side_fills_a_missing_end_from_the_other() {
        assert_eq!(side(NONE, NONE), None);
        assert_eq!(side(5, NONE), Some((5, 5)));
        assert_eq!(side(NONE, 8), Some((8, 8)));
        assert_eq!(side(3, 9), Some((3, 9)));
    }

    #[test]
    fn segments_stop_at_the_block_end() {
        let mut d = vec![0u8; 12 + 10 + 4];
        d[8..10].copy_from_slice(&12u16.to_be_bytes());
        d[10..12].copy_from_slice(&2u16.to_be_bytes());
        d[12..22].copy_from_slice(&[0, 1, 0x7F, 0xFF, 0, 5, 0x7F, 0xFF, 0, 2]);
        let s = segments(&d);
        assert_eq!(s.len(), 1);
        assert_eq!(s[0], seg(Some((1, 5)), None, 2));
    }

    #[test]
    fn envelope_splits_parities_and_expands_mixed_sides() {
        let recs = vec![seg(Some((2, 8)), Some((1, 7)), 2), seg(Some((10, 14)), None, 1)];
        assert_eq!(run_envelope(&recs, 0, 1), (Some((2, 8)), Some((1, 7))));
        // mixed 10..14 contributes both parities of the interval: even 10..14, odd 11..13
        assert_eq!(run_envelope(&recs, 1, 1), (Some((10, 14)), Some((11, 13))));
        assert_eq!(run_envelope(&recs, 0, 2), (Some((2, 14)), Some((1, 13))));
        assert_eq!(run_envelope(&recs, 5, 2), (None, None));
    }

    #[test]
    fn envelope_follows_python_negative_slices() {
        let recs = vec![seg(Some((2, 2)), None, 2), seg(Some((4, 4)), None, 2), seg(Some((6, 6)), None, 2)];
        // records[-1:0] is empty, records[-1:1] is empty, records[-2:] reaches the end
        assert_eq!(py_slice(3, -1, 1), (2, 2));
        assert_eq!(py_slice(3, -2, 3), (1, 1)); // records[-2:1]
        assert_eq!(py_slice(3, -2, 5), (1, 3));
        assert_eq!(run_envelope(&recs, -2, 5), (Some((4, 6)), None));
        assert_eq!(py_slice(3, -9, 4), (0, 0)); // stop -5 -> 0
    }

    fn good() -> Findings {
        let mut f = Findings { n04: 3, service_tile: 3, count_true: 200, ..Default::default() };
        f.fields.insert((0, "empty"), 4);
        f.fields.insert((2, "numbers"), 9);
        f.res = vec![("match", 99), ("differ", 1)];
        f
    }

    #[test]
    fn a_clean_run_has_no_problems() {
        assert!(problems(&good()).is_empty());
    }

    #[test]
    fn each_assertion_trips_on_its_own_input() {
        let mut f = good();
        f.duplicate = 1;
        assert_eq!(problems(&f), vec!["0x04 -> 0x00 tile link or duplicate tile"]);
        let mut f = good();
        f.not_tile = 1;
        f.service_tile = 2;
        assert_eq!(problems(&f).len(), 1);
        let mut f = good();
        f.count_false = 1;
        assert_eq!(problems(&f), vec!["record count differs from the tile S4 count"]);
        let mut f = good();
        f.fields.insert((3, "numbers"), 1);
        assert_eq!(problems(&f), vec!["f4 outside 0..2"]);
        let mut f = good();
        f.fields.insert((0, "mixed"), 1);
        assert_eq!(problems(&f), vec!["f4 = 0 record with numbers"]);
        let mut f = good();
        f.res = vec![("match", 97), ("differ", 3)];
        assert_eq!(problems(&f), vec!["0x0E range vs 0x04 envelope agreement below 98%"]);
        let mut f = good();
        f.res = vec![("match", 98), ("differ", 2)]; // exactly 98%: passes
        assert!(problems(&f).is_empty());
    }

    #[test]
    fn percent_format_matches_python() {
        assert_eq!(pct(0.988), "98.8%");
        assert_eq!(pct(1.0), "100.0%");
        assert_eq!(pct(0.0), "0.0%");
    }
}
