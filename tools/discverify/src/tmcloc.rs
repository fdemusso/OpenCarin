//! `discverify tmc-locations`: port of tools/verify/check_tmc_locations.py. The 0x17 location
//! chain, the 0x18 index, the record links, and with `--s12` the section 12 references of the 0x00
//! tiles (a segment must lie near the location record it names). DVD images only (512-byte sectors).
use crate::disc::{be16, be32, quietly, Disc};
use crate::pyrandom::PyRandom;
use crate::tile00::Tile00;
use crate::tmcgeom::{calibrate, layout_table, tile_data};
use crate::tmcindex::{payload, Fails, K};
use std::collections::{BTreeMap, HashMap, HashSet};

const RECORD_SIZE: usize = 100;
/// name of the failure raised when more than 1% of the section 12 triples name a code their table does not hold
const RATE: &str = "code not in table (> 1 %)";
const RECORD_SIZE_INDEX: u16 = 0x46;
const POINT_OFFSETS: [usize; 6] = [0x20, 0x38, 0x44, 0x4C, 0x54, 0x5C];
const LINKS: [&str; 6] = ["parent", "road", "prev", "next", "first", "last"];
/// lon min, lon max, lat min, lat max; includes the Canaries
const EUROPE: (f64, f64, f64, f64) = (-35.0, 65.0, 20.0, 75.0);
/// a real link is near; a random one is ~100s of km
const MAX_MEDIAN_KM: f64 = 10.0;
const LON_ORIGIN: f64 = -30.0;

#[derive(Clone)]
struct Loc {
    table: u16,
    code: u16,
    kind: &'static str,
    has_name: bool,
    parent: u16,
    road: u16,
    prev: u16,
    next: u16,
    first: u16,
    last: u16,
    points: [Option<(f64, f64)>; 6],
}

impl Loc {
    fn link(&self, name: &str) -> u16 {
        match name {
            "parent" => self.parent,
            "road" => self.road,
            "prev" => self.prev,
            "next" => self.next,
            "first" => self.first,
            _ => self.last,
        }
    }
}

struct Header {
    next_block: u32,
    prev_block: u32,
    table: u16,
    first_code: u16,
    last_code: u16,
}

fn km(a: (f64, f64), b: (f64, f64)) -> f64 {
    ((a.0 - b.0) * a.1.to_radians().cos()).hypot(a.1 - b.1) * 111.195
}

/// `_string`: a pointer into the string area must hit a NUL-terminated string; a bad one raises.
fn check_string(p: &[u8], offset: usize, lo: usize) {
    if offset == 0 {
        return;
    }
    assert!(offset >= lo && offset < p.len(), "string pointer {offset:#x} outside the string area");
    assert!(p[offset..].contains(&0), "string at {offset:#x} has no terminator");
}

/// `parse_0x17`: one block payload (header included).
fn parse_0x17(p: &[u8], record_size: usize) -> (Header, Vec<Loc>) {
    assert!(p.len() >= 0x1A, "0x17 block shorter than its header");
    let h = Header {
        next_block: be32(p, 0x0C),
        prev_block: be32(p, 0x10),
        table: be16(p, 0x14),
        first_code: be16(p, 0x16),
        last_code: be16(p, 0x18),
    };
    let (off, cnt) = (be16(p, 8) as usize, be16(p, 10) as usize);
    let end = off + record_size * cnt;
    let mut locs = Vec::with_capacity(cnt);
    for i in 0..cnt {
        let r = off + record_size * i;
        let code = be16(p, r);
        let bits = p[r + 2];
        let ptr: Vec<usize> = (0..4).map(|k| be16(p, r + 6 + 2 * k) as usize).collect();
        let mut points = [None; 6];
        for (k, &o) in POINT_OFFSETS.iter().enumerate() {
            if o + 8 > record_size {
                continue;
            }
            let (x, y) = (be32(p, r + o), be32(p, r + o + 4));
            if x != 0 || y != 0 {
                let lon = x as f64 / K + LON_ORIGIN;
                points[k] = Some((if lon > 180.0 { lon - 360.0 } else { lon }, y as f64 / K));
            }
        }
        let _unknown_05 = p[r + 5];
        for &q in &ptr {
            check_string(p, q, end);
        }
        let kind = match bits {
            0 => "area",
            1 => "line",
            _ => "point",
        };
        locs.push(Loc {
            table: h.table,
            code,
            kind,
            has_name: ptr[2] != 0,
            parent: be16(p, r + 0x0E),
            road: be16(p, r + 0x10),
            prev: be16(p, r + 0x12),
            next: be16(p, r + 0x14),
            first: be16(p, r + 0x18),
            last: be16(p, r + 0x1A),
            points,
        });
    }
    (h, locs)
}

/// `parse_0x18`: (table id, [(0x17 BLOCK_ID, first location code)] in chain order).
fn parse_0x18(p: &[u8]) -> (u16, Vec<(u32, u16)>) {
    let (off, cnt, table) = (be16(p, 8) as usize, be16(p, 10) as usize, be16(p, 12));
    let runs = (0..cnt)
        .map(|i| (be32(p, off + 8 * i), be16(p, off + 8 * i + 4)))
        .filter(|r| r.0 != 0)
        .collect();
    (table, runs)
}

fn check_records(locs: &[Loc], fail: &mut Fails) {
    // by_table[table][code] = record (the last one wins, the position is the first one's)
    let mut tables: Vec<(HashMap<u16, usize>, Vec<u16>)> = Vec::new();
    let mut slot_of: HashMap<u16, usize> = HashMap::new();
    for (i, l) in locs.iter().enumerate() {
        let slot = *slot_of.entry(l.table).or_insert_with(|| {
            tables.push((HashMap::new(), Vec::new()));
            tables.len() - 1
        });
        let (codes, order) = &mut tables[slot];
        if codes.insert(l.code, i).is_none() {
            order.push(l.code);
        }
    }
    for (codes, order) in &tables {
        for code in order {
            let loc = &locs[codes[code]];
            for name in LINKS {
                let v = loc.link(name);
                fail.flag(&format!("link {name} not in table"), v != 0 && !codes.contains_key(&v));
            }
            if loc.next != 0 && codes.contains_key(&loc.next) {
                fail.flag("next.prev != this", locs[codes[&loc.next]].prev != loc.code);
            }
            for p in loc.points.iter().flatten() {
                fail.flag(
                    "point outside the European range",
                    !(EUROPE.0 < p.0 && p.0 < EUROPE.1 && EUROPE.2 < p.1 && p.1 < EUROPE.3),
                );
            }
        }
    }
}

fn check_link_distances(dists: &[f64], baseline: &[f64], fail: &mut Fails) {
    if dists.is_empty() {
        fail.add("no section 12 point links found", 1);
        return;
    }
    let (mut d, mut b) = (dists.to_vec(), baseline.to_vec());
    d.sort_by(|x, y| x.partial_cmp(y).unwrap());
    b.sort_by(|x, y| x.partial_cmp(y).unwrap());
    fail.flag("median link distance too large", d[d.len() / 2] > MAX_MEDIAN_KM);
    fail.flag("link no nearer than random", !b.is_empty() && d[d.len() / 2] * 10.0 > b[b.len() / 2]);
}

fn dict_repr<K: std::fmt::Display>(items: &[(K, i64)]) -> String {
    format!("{{{}}}", items.iter().map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>().join(", "))
}

fn table_label(t: u16) -> String {
    format!("{t:#05x} (LTN {}, CC {:X})", t >> 4, t & 0xF)
}

pub struct Opts {
    pub path: String,
    pub s12: bool,
    pub stride: usize,
    /// failures that must be there (empty: none may); the rate failure counts as `code not in table` = the unresolved triples
    pub expect: crate::expect::Counts,
}

pub fn run(o: &Opts) -> i32 {
    let disc = match Disc::open(&o.path) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    let (table, dbrel) = layout_table(&disc);
    let mut fail = Fails::default();

    let mut p17: Vec<(u32, Vec<u8>)> = Vec::new();
    let mut p18: Vec<(u32, Vec<u8>)> = Vec::new();
    let mut tiles: Vec<u32> = Vec::new();
    let mut found: Vec<(u16, u32, u32)> = Vec::new();
    disc.walk_strict(|v, h| found.push((h.btype, v as u32, h.bid & 0xFF)));
    for (t, sector, len) in found {
        let bid = (sector << 8) | len;
        match t {
            0x17 => p17.push((bid, payload(&disc, sector, len))),
            0x18 => p18.push((bid, payload(&disc, sector, len))),
            0x00 => tiles.push(sector),
            _ => {}
        }
    }
    println!("blocks: 0x17 {}, 0x18 {}, 0x00 {}", p17.len(), p18.len(), tiles.len());

    // 1. chain and 0x18
    let size = table.get(&RECORD_SIZE_INDEX).map_or(RECORD_SIZE, |&v| v as usize);
    let parsed: Vec<(u32, Header, Vec<Loc>)> = p17
        .iter()
        .map(|(bid, p)| {
            let (h, l) = parse_0x17(p, size);
            (*bid, h, l)
        })
        .collect();
    let pos: HashMap<u32, usize> = parsed.iter().enumerate().map(|(i, p)| (p.0, i)).collect();
    let heads: Vec<u32> = parsed.iter().filter(|p| p.1.prev_block == 0).map(|p| p.0).collect();
    fail.flag("0x17 chain heads != 1", heads.len() != 1);
    let mut order: Vec<u32> = Vec::new();
    let mut cur = heads.first().copied().unwrap_or(0);
    while pos.contains_key(&cur) && !order.contains(&cur) {
        order.push(cur);
        cur = parsed[pos[&cur]].1.next_block;
    }
    fail.flag("0x17 chain does not cover all blocks", order.len() != parsed.len());
    for (_, h, recs) in &parsed {
        let codes: Vec<u16> = recs.iter().map(|r| r.code).collect();
        let mut sorted = codes.clone();
        sorted.sort();
        fail.flag(
            "0x17 codes not first..last ascending",
            recs.is_empty() || codes[0] != h.first_code || codes[codes.len() - 1] != h.last_code || codes != sorted,
        );
    }
    let mut tables: BTreeMap<u16, usize> = BTreeMap::new();
    for (_, p) in &p18 {
        let (table_id, runs) = parse_0x18(p);
        let in_table: Vec<u32> = order.iter().copied().filter(|b| parsed[pos[b]].1.table == table_id).collect();
        let got: Vec<u32> = runs.iter().map(|r| r.0).collect();
        fail.flag("0x18 run != 0x17 blocks of the table", got != in_table);
        tables.insert(table_id, runs.len());
    }
    let with_17: HashSet<u16> = parsed.iter().map(|p| p.1.table).collect();
    fail.add("0x17 tables without 0x18", with_17.iter().filter(|t| !tables.contains_key(t)).count() as i64);
    let locs: Vec<Loc> = order.iter().flat_map(|b| parsed[pos[b]].2.iter().cloned()).collect();
    println!("0x18: {} tables over {} blocks; {} location records", tables.len(), tables.values().sum::<usize>(), locs.len());
    for (t, n) in &tables {
        println!("  table {}: {n} blocks", table_label(*t));
    }

    // 2. records
    let mut kinds: Vec<(&str, i64)> = Vec::new();
    for l in &locs {
        match kinds.iter_mut().find(|k| k.0 == l.kind) {
            Some(k) => k.1 += 1,
            None => kinds.push((l.kind, 1)),
        }
    }
    let kinds_txt: Vec<(String, i64)> = kinds.iter().map(|(k, v)| (format!("'{k}'"), *v)).collect();
    println!("kinds: {} ; without a name: {}", dict_repr(&kinds_txt), locs.iter().filter(|r| !r.has_name).count());
    check_records(&locs, &mut fail);

    // 3. section 12
    let mut unresolved = 0;
    if o.s12 {
        let sb_subrel = be16(disc.raw(0, 2), 0x22);
        let subrel = calibrate(&disc, &table, dbrel, sb_subrel);
        let mut points: Vec<Loc> = Vec::new();
        let mut point_slot: HashMap<(u16, u16), usize> = HashMap::new();
        for r in locs.iter().filter(|r| r.kind == "point" && r.points[0].is_some()) {
            match point_slot.get(&(r.table, r.code)) {
                Some(&i) => points[i] = r.clone(),
                None => {
                    point_slot.insert((r.table, r.code), points.len());
                    points.push(r.clone());
                }
            }
        }
        let mut pts_by_table: HashMap<u16, Vec<usize>> = HashMap::new();
        for (i, r) in points.iter().enumerate() {
            pts_by_table.entry(r.table).or_default().push(i);
        }
        let have: HashSet<u16> = locs.iter().map(|r| r.table).collect();
        let mut known: HashMap<(u16, u16), &Loc> = HashMap::new();
        for r in &locs {
            known.insert((r.table, r.code), r);
        }
        let mut rnd = PyRandom::new(1);
        let mut n = Fails::default();
        let mut dists: Vec<f64> = Vec::new();
        let mut base: Vec<f64> = Vec::new();
        let mut unknown: Vec<(u16, i64)> = Vec::new();
        // unresolved codes per table: (count, lowest code, highest code)
        let mut missing: BTreeMap<u16, (i64, u16, u16)> = BTreeMap::new();
        let mut directions: BTreeMap<(usize, &str), i64> = BTreeMap::new();
        let nearest = |poly: &[(f64, f64)], l: &Loc| -> f64 {
            poly.iter().flat_map(|&v| l.points.iter().flatten().map(move |&q| km(v, q))).fold(f64::INFINITY, f64::min)
        };
        for &s in tiles.iter().step_by(o.stride) {
            let (_ty, data) = tile_data(&disc, s, &table, dbrel, subrel);
            let t = match data {
                Some(d) => match quietly(|| Tile00::parse(&d, &table)) {
                    Ok(Ok(t)) => Some(t),
                    _ => None,
                },
                None => None,
            };
            let Some(t) = t else {
                n.add("tiles not parsed", 1);
                continue;
            };
            for sg in &t.segs {
                if sg.tmc.is_empty() {
                    continue;
                }
                let poly = t.polyline(sg);
                for e in &sg.tmc {
                    assert!(e.len() == 6, "struct.unpack(\">HHH\") needs 6 bytes");
                    let (direction, code, flags) = (be16(e, 0) as usize, be16(e, 2), be16(e, 4));
                    let tab = flags & 0x3FF;
                    n.add("triples", 1);
                    if !have.contains(&tab) {
                        n.add("table without 0x17", 1);
                        match unknown.iter_mut().find(|u| u.0 == tab) {
                            Some(u) => u.1 += 1,
                            None => unknown.push((tab, 1)),
                        }
                        continue;
                    }
                    let Some(loc) = known.get(&(tab, code)) else {
                        n.add("code not in table", 1);
                        let m = missing.entry(tab).or_insert((0, code, code));
                        *m = (m.0 + 1, m.1.min(code), m.2.max(code));
                        continue;
                    };
                    n.add("resolved", 1);
                    *directions.entry((direction, loc.kind)).or_default() += 1;
                    if point_slot.contains_key(&(tab, code)) {
                        dists.push(nearest(&poly, loc));
                        let list = &pts_by_table[&tab];
                        let other = &points[list[rnd.randbelow(list.len())]];
                        base.push(nearest(&poly, other));
                    }
                }
            }
        }
        println!("section 12: {}", dict_repr(&n.bad().iter().map(|(k, v)| (format!("'{k}'"), *v)).collect::<Vec<_>>()));
        let dirs: Vec<(String, i64)> = directions.iter().map(|(&(d, k), &v)| (format!("({d}, '{k}')"), v)).collect();
        println!("  direction x kind: {}", dict_repr(&dirs));
        let mut by_count = unknown.clone();
        by_count.sort_by(|a, b| b.1.cmp(&a.1)); // stable: ties keep insertion order, like most_common()
        let unk: Vec<(String, i64)> = by_count.iter().map(|&(t, c)| (format!("'{}'", table_label(t)), c)).collect();
        println!("  tables used but not on the disc: {}", dict_repr(&unk));
        fail.flag(RATE, n.get("code not in table") as f64 > 0.01 * n.get("triples").max(1) as f64);
        unresolved = n.get("code not in table");
        if fail.get(RATE) != 0 || !o.expect.is_empty() {
            for (t, (k, lo, hi)) in &missing {
                let codes: Vec<u16> = locs.iter().filter(|r| r.table == *t).map(|r| r.code).collect();
                println!("  not in table {}: {k} triples, codes {lo}..{hi}; the table holds codes {:?}..{:?}", table_label(*t), codes.iter().min().unwrap(), codes.iter().max().unwrap());
            }
        }
        if !dists.is_empty() {
            dists.sort_by(|a, b| a.partial_cmp(b).unwrap());
            base.sort_by(|a, b| a.partial_cmp(b).unwrap());
            println!(
                "  {} point links: distance segment vertex -> record point, km: p50 {:.2}, p90 {:.2}; random point of the same table: p50 {:.0}",
                dists.len(),
                dists[dists.len() / 2],
                dists[(dists.len() as f64 * 0.9) as usize],
                base[base.len() / 2]
            );
        }
        check_link_distances(&dists, &base, &mut fail);
    }

    let bad = fail.bad();
    if bad.is_empty() {
        println!("failures: none");
    } else {
        let txt: Vec<(String, i64)> = bad.iter().map(|(k, v)| (format!("'{k}'"), *v)).collect();
        println!("failures: {}", dict_repr(&txt));
    }
    let got = bad.iter().map(|(k, v)| if *k == RATE { ("code not in table".to_string(), unresolved) } else { (k.to_string(), *v) }).collect();
    crate::expect::verdict(&got, &o.expect)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loc(table: u16, code: u16) -> Loc {
        Loc { table, code, kind: "point", has_name: true, parent: 0, road: 0, prev: 0, next: 0, first: 0, last: 0, points: [None; 6] }
    }

    #[test]
    fn links_outside_the_table_and_asymmetric_next_are_flagged() {
        let mut a = loc(1, 10);
        let mut b = loc(1, 11);
        a.next = 11;
        b.prev = 10; // symmetric: fine
        let mut f = Fails::default();
        check_records(&[a.clone(), b.clone()], &mut f);
        assert!(f.bad().is_empty());
        b.prev = 99; // next.prev != this
        a.parent = 77; // not in the table
        let mut f = Fails::default();
        check_records(&[a, b], &mut f);
        let bad: Vec<&str> = f.bad().iter().map(|x| x.0).collect();
        assert_eq!(bad, vec!["link parent not in table", "link prev not in table", "next.prev != this"]);
    }

    #[test]
    fn points_outside_europe_are_flagged_and_keys_keep_first_touch_order() {
        let mut a = loc(1, 1);
        a.points[0] = Some((10.0, 50.0));
        let mut b = loc(1, 2);
        b.points[3] = Some((120.0, 50.0));
        let mut f = Fails::default();
        check_records(&[a, b], &mut f);
        assert_eq!(f.bad(), vec![("point outside the European range", 1)]);
    }

    #[test]
    fn link_distance_rules() {
        let mut f = Fails::default();
        check_link_distances(&[], &[], &mut f);
        assert_eq!(f.bad(), vec![("no section 12 point links found", 1)]);
        let mut f = Fails::default();
        check_link_distances(&[1.0, 2.0, 3.0], &[300.0, 400.0, 500.0], &mut f);
        assert!(f.bad().is_empty());
        let mut f = Fails::default();
        check_link_distances(&[20.0, 30.0, 40.0], &[100.0, 100.0, 100.0], &mut f);
        assert_eq!(f.bad().len(), 2); // median above 10 km and not 10x nearer than random
    }

    #[test]
    fn table_labels_match_the_python_format() {
        assert_eq!(table_label(0x1c5), "0x1c5 (LTN 28, CC 5)");
        assert_eq!(table_label(0x5), "0x005 (LTN 0, CC 5)");
    }
}
