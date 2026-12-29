//! `discverify tmc-index`: port of tools/verify/check_tmc_index.py
//! (TMC index blocks 0x17, 0x18, 0x19, 0x1A, 0x1B and their links to 0x07 / 0x0A).
use crate::disc::{be16, be32, bei16, bei32, cstr, inflate, Disc};
use std::collections::{BTreeMap, HashMap, HashSet};

pub const K: f64 = 2_000_000_000.0 / 360.0;

/// RDS/TMC country code (PI high nibble) by ISO 3166 code.
pub const RDS_CC: [(&str, u16); 13] = [
    ("at", 0xA), ("ch", 0x4), ("de", 0xD), ("cz", 0x2), ("es", 0xE), ("dk", 0x9), ("it", 0x5),
    ("gb", 0xC), ("no", 0xF), ("nl", 0x8), ("fr", 0xF), ("be", 0x6), ("se", 0xE),
];

/// Insertion-ordered failure counter (the Python `Counter` printed with zero entries removed).
#[derive(Default)]
pub struct Fails {
    items: Vec<(String, i64)>,
}

impl Fails {
    pub fn add(&mut self, key: &str, n: i64) {
        match self.items.iter_mut().find(|i| i.0 == key) {
            Some(i) => i.1 += n,
            None => self.items.push((key.to_string(), n)),
        }
    }
    pub fn flag(&mut self, key: &str, cond: bool) {
        self.add(key, cond as i64);
    }
    /// `Counter.__getitem__`: 0 for a key never touched, without creating it.
    pub fn get(&self, key: &str) -> i64 {
        self.items.iter().find(|i| i.0 == key).map_or(0, |i| i.1)
    }
    pub fn bad(&self) -> Vec<(&str, i64)> {
        self.items.iter().filter(|i| i.1 != 0).map(|i| (i.0.as_str(), i.1)).collect()
    }
}

/// Payload (header included) of a CF 0 / CF 2 block; panics otherwise, as `CarinBlock.payload` would
/// raise for a block without a decoder.
pub fn payload(disc: &Disc, sector: u32, length: u32) -> Vec<u8> {
    let raw = disc.raw(sector as usize, length as usize);
    match raw[6] {
        0 => raw.to_vec(),
        2 => {
            let mut body = Vec::new();
            assert!(inflate(raw, &mut body), "zlib error in block at sector {sector}");
            let mut d = raw[..8].to_vec();
            d.extend(body);
            d
        }
        cf => panic!("block at sector {sector}: no decoder for CF={cf} in this check"),
    }
}

/// `heads`: BLOCK_ID -> (next, prev). Returns the chain starting at its only head.
pub fn chain(heads: &HashMap<u32, (u32, u32)>) -> Vec<u32> {
    let first: Vec<u32> = heads.iter().filter(|(_, h)| h.1 == 0).map(|(b, _)| *b).collect();
    assert!(first.len() == 1, "{} chain heads", first.len());
    let (mut out, mut cur) = (Vec::new(), first[0]);
    while cur != 0 {
        out.push(cur);
        assert!(out.len() <= heads.len(), "chain does not terminate (cycle)");
        cur = heads.get(&cur).unwrap_or_else(|| panic!("chain link {cur:#x} is not a block of this type")).0;
    }
    assert!(out.len() == heads.len(), "chain covers {} of {}", out.len(), heads.len());
    out
}

pub fn countries(disc: &Disc) -> HashMap<u16, String> {
    let mut out = HashMap::new();
    let cd = crate::profile::cd_id(disc);
    for sector in crate::profile::system_for(cd.as_deref()).country_blocks.map(|b| b >> 8) {
        let ln = be32(disc.raw(sector as usize, 1), 0) & 0xFF;
        let p = payload(disc, sector, ln);
        let (off, cnt) = (be16(&p, 0x0C) as usize, be16(&p, 0x0E) as usize);
        for i in 0..cnt {
            let r = off + 56 * i;
            let iso: String = p[r + 0x2E..r + 0x30].iter().map(|&c| c as char).collect();
            out.insert(be16(&p, r + 0x28), iso);
        }
    }
    out
}

fn dict_repr(items: &[(&str, i64)]) -> String {
    format!("{{{}}}", items.iter().map(|(k, v)| format!("'{k}': {v}")).collect::<Vec<_>>().join(", "))
}

pub fn run(path: &str, geometry: bool) -> i32 {
    let disc = match Disc::open(path) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    let types = [0x17u16, 0x18, 0x19, 0x1A, 0x1B];
    let mut by_type: BTreeMap<u16, BTreeMap<u32, Vec<u8>>> = types.iter().map(|t| (*t, BTreeMap::new())).collect();
    let mut found: Vec<(u16, u32, u32)> = Vec::new();
    disc.walk_strict(|v, h| {
        if by_type.contains_key(&h.btype) {
            found.push((h.btype, v as u32, h.bid & 0xFF));
        }
    });
    for (t, sector, ln) in found {
        by_type.get_mut(&t).unwrap().insert((sector << 8) | ln, payload(&disc, sector, ln));
    }
    println!(
        "blocks: {{{}}}",
        by_type.iter().map(|(t, v)| format!("'{t:#04x}': {}", v.len())).collect::<Vec<_>>().join(", ")
    );
    let mut fail = Fails::default();

    // 1. 0x17 chain: +0x0C next, +0x10 prev, +0x14 table, +0x16 first code, +0x18 last code
    let h17: HashMap<u32, (u32, u32, u16, u16, u16)> = by_type[&0x17]
        .iter()
        .map(|(b, p)| (*b, (be32(p, 0x0C), be32(p, 0x10), be16(p, 0x14), be16(p, 0x16), be16(p, 0x18))))
        .collect();
    let heads17: HashMap<u32, (u32, u32)> = h17.iter().map(|(b, h)| (*b, (h.0, h.1))).collect();
    let order17 = chain(&heads17);
    for (b, p) in &by_type[&0x17] {
        let (off, cnt) = (be16(p, 8) as usize, be16(p, 10) as usize);
        let codes: Vec<u16> = (0..cnt).map(|i| be16(p, off + 100 * i)).collect();
        let h = &h17[b];
        fail.flag(
            "0x17 codes not first..last ascending",
            codes[0] != h.3 || codes[codes.len() - 1] != h.4 || !codes.windows(2).all(|w| w[0] <= w[1]),
        );
    }

    // 2. 0x18 -> 0x17
    let mut tables: HashMap<u16, (u32, u16)> = HashMap::new();
    for (b, p) in &by_type[&0x18] {
        let (off, cnt, table) = (be16(p, 8) as usize, be16(p, 10) as usize, be16(p, 12));
        let recs: Vec<(u32, u16, u16)> = (0..cnt).map(|i| (be32(p, off + 8 * i), be16(p, off + 8 * i + 4), be16(p, off + 8 * i + 6))).collect();
        let (body, term) = (&recs[..recs.len() - 1], recs[recs.len() - 1]);
        let run: Vec<u32> = body.iter().map(|r| r.0).collect();
        let i = order17.iter().position(|x| *x == run[0]).expect("0x18 run start is not in the 0x17 chain");
        let slice = &order17[i..(i + run.len()).min(order17.len())];
        fail.flag("0x18 run != 0x17 chain slice", run != slice);
        fail.flag(
            "0x18 run mixes tables / key mismatch",
            body.iter().any(|r| h17[&r.0].2 != table || h17[&r.0].3 != r.1 || r.2 != 0),
        );
        fail.flag("0x18 run not the whole table", h17.values().filter(|h| h.2 == table).count() != run.len());
        fail.flag(
            "0x18 terminator != {0, last+1, 0}",
            !(term.0 == 0 && term.1 as u32 == h17[&run[run.len() - 1]].4 as u32 + 1 && term.2 == 0),
        );
        tables.insert(table, (*b, body[0].1));
    }
    let covered: i64 = by_type[&0x18].values().map(|p| be16(p, 10) as i64 - 1).sum();
    println!("0x18: {} tables cover {covered} / {} 0x17 blocks", tables.len(), h17.len());

    // 3. 0x07 SECTION_1
    let p07 = payload(&disc, 3, be32(disc.raw(3, 1), 0) & 0xFF);
    let (off, cnt) = (be16(&p07, 12) as usize, be16(&p07, 14) as usize);
    let cmap = countries(&disc);
    for i in 0..cnt {
        let o = off + 20 * i;
        let (b18, table, first, name) = (be32(&p07, o), be16(&p07, o + 4), be16(&p07, o + 6), be16(&p07, o + 8) as usize);
        let (flag, cid, zero, loff, lcnt) = (p07[o + 11], be16(&p07, o + 12), be16(&p07, o + 14), be16(&p07, o + 16) as usize, be16(&p07, o + 18) as usize);
        let iso = cmap.get(&cid).map(|s| s.as_str()).unwrap_or("?");
        fail.flag("0x07 S1 != 0x18 (BLOCK_ID, table, first code)", tables.get(&table) != Some(&(b18, first)));
        let rds = RDS_CC.iter().find(|r| r.0 == iso).map(|r| r.1);
        fail.flag("0x07 S1 table low nibble != RDS CC", rds != Some(table & 0xF));
        let ids: Vec<u16> = (0..lcnt).map(|j| be16(&p07, loff + 2 * j)).collect();
        fail.flag("0x07 S1 country list != [COUNTRY_ID]", ids != [cid] || zero != 0);
        let text = cstr(&p07, name);
        println!(
            "  table {:#05x} (LTN {:2}, CC {:X}) country {:#04x} {} '{}' flag {}  first code {}",
            table, table >> 4, table & 0xF, cid, iso, text, flag, first
        );
    }

    // 4. 0x19 chain, sorted keys, record links
    let h19: HashMap<u32, (u32, u32, [i16; 2], [i16; 2])> = by_type[&0x19]
        .iter()
        .map(|(b, p)| {
            (*b, (be32(p, 0x0C), be32(p, 0x10), [bei16(p, 0x14), bei16(p, 0x16)], [bei16(p, 0x18), bei16(p, 0x1A)]))
        })
        .collect();
    let heads19: HashMap<u32, (u32, u32)> = h19.iter().map(|(b, h)| (*b, (h.0, h.1))).collect();
    let order19 = chain(&heads19);
    let mut keys: Vec<(i16, i16)> = Vec::new();
    let mut starts: HashSet<(u32, u16)> = HashSet::new();
    for b in &order19 {
        let p = &by_type[&0x19][b];
        let (off, cnt) = (be16(p, 8) as usize, be16(p, 10) as usize);
        let ks: Vec<(i16, i16)> = (0..cnt).map(|i| (bei16(p, off + 40 * i), bei16(p, off + 40 * i + 2))).collect();
        let h = &h19[b];
        fail.flag("0x19 +0x14/+0x18 != first/last key", (ks[0].0, ks[0].1) != (h.2[0], h.2[1]) || (ks[ks.len() - 1].0, ks[ks.len() - 1].1) != (h.3[0], h.3[1]));
        keys.extend(ks);
        for i in 0..cnt {
            starts.insert((*b, (off + 40 * i) as u16));
        }
    }
    let u: Vec<(u16, u16)> = keys.iter().map(|k| (k.0 as u16, k.1 as u16)).collect();
    fail.flag("0x19 keys not sorted (unsigned)", !u.windows(2).all(|w| w[0] <= w[1]));
    let mut links = 0;
    for &(b, off) in &starts {
        let p = &by_type[&0x19][&b];
        let off = off as usize;
        let (b1, b2) = (be32(p, off + 8), be32(p, off + 12));
        let (o1, o2) = (be16(p, off + 0x16), be16(p, off + 0x18));
        for (lb, lo) in [(b1, o1), (b2, o2)] {
            if lb != 0 {
                links += 1;
                fail.flag("0x19 link not a record start", !starts.contains(&(lb, lo)));
            } else {
                fail.flag("0x19 null link with offset", lo != 0);
            }
        }
    }
    println!("0x19: {} records, {links} record links", keys.len());

    // 5. 0x1A -> 0x19
    assert!(by_type[&0x1A].len() == 1, "expected exactly one 0x1A block");
    let (b1a, p1a) = by_type[&0x1A].iter().next().unwrap();
    let (off, cnt) = (be16(p1a, 8) as usize, be16(p1a, 10) as usize);
    let recs: Vec<(u32, i16, i16)> = (0..=cnt).map(|i| (be32(p1a, off + 8 * i), bei16(p1a, off + 8 * i + 4), bei16(p1a, off + 8 * i + 6))).collect();
    let body = &recs[..recs.len() - 1];
    fail.flag("0x1A != 0x19 chain", body.iter().map(|r| r.0).collect::<Vec<_>>() != order19);
    fail.flag(
        "0x1A key != first key",
        body.iter().any(|r| {
            let h = h19.get(&r.0).expect("0x1A names a block that is not a 0x19 block");
            h.2 != [r.1, r.2]
        }),
    );
    let last = &h19[&order19[order19.len() - 1]].3;
    fail.flag("0x1A terminator != {0, last key}", recs[recs.len() - 1] != (0, last[0], last[1]));
    println!("0x1A: {cnt} entries, 0x19 chain {} blocks", order19.len());

    // 6. 0x1B
    assert!(by_type[&0x1B].len() == 1, "expected exactly one 0x1B block");
    let (b1b, p1b) = by_type[&0x1B].iter().next().unwrap();
    let (off, cnt) = (be16(p1b, 8) as usize, be16(p1b, 10) as usize);
    let (root, kx, ky, x0, y0) = (be32(p1b, off), bei16(p1b, off + 4), bei16(p1b, off + 6), bei32(p1b, off + 8), bei32(p1b, off + 12));
    let (u0, u1, cid) = (be16(p1b, off + 16), be16(p1b, off + 18), be16(p1b, off + 20));
    fail.flag("0x1B root != 0x1A", root != *b1a || cnt != 1);
    fail.flag("0x1B key != first key", (kx, ky) != keys[0]);
    fail.flag("0x1B not in 0x07 layer directory", !p07[0x14..0x174].windows(4).any(|w| w == b1b.to_be_bytes()));
    println!(
        "0x1B: origin {:.4} E, {:.4} N, u16 {:#x} {:#x}, country {:#04x} {}",
        x0 as f64 / K - 30.0,
        y0 as f64 / K,
        u0,
        u1,
        cid,
        cmap.get(&cid).map(|s| s.as_str()).unwrap_or("?")
    );

    // 7. key projection
    if geometry {
        crate::tmcgeom::check_geometry(&disc, &by_type[&0x19], x0, y0, &mut fail);
    }

    let bad = fail.bad();
    println!("failures: {}", if bad.is_empty() { "none".to_string() } else { dict_repr(&bad) });
    if bad.is_empty() { 0 } else { 1 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chain_follows_next_links() {
        let heads: HashMap<u32, (u32, u32)> = [(0x100, (0x200, 0)), (0x200, (0x300, 0x100)), (0x300, (0, 0x200))].into_iter().collect();
        assert_eq!(chain(&heads), vec![0x100, 0x200, 0x300]);
    }

    #[test]
    #[should_panic(expected = "chain heads")]
    fn chain_with_two_heads_panics() {
        let heads: HashMap<u32, (u32, u32)> = [(1, (0, 0)), (2, (0, 0))].into_iter().collect();
        chain(&heads);
    }

    #[test]
    #[should_panic(expected = "covers")]
    fn chain_not_covering_all_blocks_panics() {
        let heads: HashMap<u32, (u32, u32)> = [(1, (0, 0)), (2, (0, 1))].into_iter().collect();
        chain(&heads);
    }

    #[test]
    fn fails_only_reports_nonzero_in_first_seen_order() {
        let mut f = Fails::default();
        f.flag("b", false);
        f.flag("a", true);
        f.flag("b", true);
        f.add("c", 0);
        assert_eq!(f.bad(), vec![("b", 1), ("a", 1)]);
        assert_eq!(dict_repr(&f.bad()), "{'b': 1, 'a': 1}");
    }
}
