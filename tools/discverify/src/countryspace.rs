//! `discverify country-space`: how many sectors each COUNTRY_ID uses on a disc, per block type group.
//!
//! A block belongs to a country when it is reached from that country's `0x0A` record: the `0x0D` city trie, the
//! `0x0C` city records, their `0x0F` road-name tries, the `0x0E` street blocks, the `0x00` tiles those streets link to
//! (and the city centre tile), the `0x04` house-number block of such a tile, and the `0x11` POI-name tries down to
//! `0x10` POI blocks (01-architecture.md 4.4.1, 03-road-network.md 6.3.2). `0x18` TMC index blocks belong to the
//! COUNTRY_ID of their `0x07` SECTION_1 record. A block reached from more than one country is counted as shared.
//! Road tiles (`0x00`-`0x03`) no street links to are only estimated: the country of the nearest linked tile of the same
//! type, by tile centre. Everything else (layers, `0x06`, `0x17`, `0x19`, ...) has no verified link to a country and
//! is listed as not attributable.
use crate::disc::{be16, be32, cstr, quietly, Disc};
use crate::tmcgeom::{calibrate, layout_table, tile_data, tile_frame_full};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

pub type Table = HashMap<u16, u16>;

pub struct Ctx<'a> {
    pub disc: &'a Disc,
    pub table: Table,
    pub dbrel: u16,
    pub subrel: u16,
    /// sector -> (length, type)
    pub blocks: HashMap<u32, (u8, u16)>,
    cache: std::cell::RefCell<HashMap<u32, std::rc::Rc<Vec<u8>>>>,
}

impl Ctx<'_> {
    fn ty(&self, bid: u32) -> Option<u16> {
        self.blocks.get(&(bid >> 8)).map(|b| b.1)
    }
    fn dec_cached(&self, bid: u32) -> Option<std::rc::Rc<Vec<u8>>> {
        if let Some(d) = self.cache.borrow().get(&bid) {
            return Some(d.clone());
        }
        let d = std::rc::Rc::new(self.dec(bid)?);
        self.cache.borrow_mut().insert(bid, d.clone());
        Some(d)
    }
    pub fn dec(&self, bid: u32) -> Option<Vec<u8>> {
        if !self.blocks.contains_key(&(bid >> 8)) {
            return None;
        }
        quietly(|| tile_data(self.disc, bid >> 8, &self.table, self.dbrel, self.subrel).1).ok().flatten()
    }
}

pub struct Country {
    pub cid: u16,
    pub iso: String,
    pub name: String,
    city_roots: Vec<(u32, u16, u16)>,
    s3: Vec<(u32, u16, u16)>,
}

/// Leaf targets (BLOCK_ID, offset, count) of a letter trie, plus every trie block visited.
fn walk_trie(cx: &Ctx, root: (u32, u16, u16), seen: &mut HashSet<u32>) -> Vec<(u32, u16, u16)> {
    let mut leaves = Vec::new();
    let mut stack = vec![root];
    let mut done: HashSet<(u32, u16)> = HashSet::new();
    while let Some((bid, off, cnt)) = stack.pop() {
        if bid == 0 || !done.insert((bid, off)) {
            continue;
        }
        let Some(d) = cx.dec_cached(bid) else { continue };
        seen.insert(bid >> 8);
        for i in 0..cnt as usize {
            let o = off as usize + 12 * i;
            if o + 12 > d.len() {
                break;
            }
            let (t, leaf, toff, tcnt) = (be32(&d, o), d[o + 5], be16(&d, o + 6), be16(&d, o + 8));
            if leaf == 1 {
                leaves.push((t, toff, tcnt));
            } else {
                stack.push((t, toff, tcnt));
            }
        }
    }
    leaves
}

fn s3_records(d: &[u8], at: usize) -> Vec<(u32, u16, u16)> {
    let (o, n) = (be16(d, at) as usize, be16(d, at + 2) as usize);
    (0..n)
        .filter(|i| o + 12 * i + 12 <= d.len())
        .map(|i| (be32(d, o + 12 * i), be16(d, o + 12 * i + 4), be16(d, o + 12 * i + 6)))
        .collect()
}

fn read_countries(cx: &Ctx) -> Vec<Country> {
    let mut by_id: BTreeMap<u16, Country> = BTreeMap::new();
    let mut zero = 0;
    let mut sects: Vec<u32> = cx.blocks.iter().filter(|(_, b)| b.1 == 0x0A).map(|(s, _)| *s).collect();
    sects.sort_unstable();
    for s in sects {
        let bid = (s << 8) | cx.blocks[&s].0 as u32;
        let Some(d) = cx.dec(bid) else { continue };
        let (o0, n0) = (be16(&d, 8) as usize, be16(&d, 10) as usize);
        let (o3, n3) = (be16(&d, 20) as usize, be16(&d, 22) as usize);
        for i in 0..n0 {
            let e = o0 + 8 * i;
            let name = cstr(&d, be16(&d, e) as usize);
            let r = be32(&d, e + 4) as usize;
            let rr = &d[r..r + 56];
            let cid = be16(rr, 0x28);
            if cid == 0x400 || name == "europe" {
                continue;
            }
            let c = by_id.entry(cid).or_insert_with(|| Country {
                cid,
                iso: String::from_utf8_lossy(&rr[0x2E..0x30]).to_string(),
                name: name.clone(),
                city_roots: Vec::new(),
                s3: Vec::new(),
            });
            let root = (be32(rr, 0), be16(rr, 4), be16(rr, 6));
            if !c.city_roots.contains(&root) {
                c.city_roots.push(root);
            }
            let (so, sc) = (be16(rr, 0x18) as usize, be16(rr, 0x1A) as usize);
            let recs = range_records(&d, o3, n3, so as u16, sc as u16);
            if recs.is_empty() && sc > 0 {
                zero += 1;
            }
            for rec in recs {
                if !c.s3.contains(&rec) {
                    c.s3.push(rec);
                }
            }
        }
    }
    if zero > 0 {
        println!("WARN {zero} 0x0A country records name S3 records past the end of the section");
    }
    by_id.into_values().collect()
}

fn mib(sectors: u64) -> f64 {
    sectors as f64 * 512.0 / 1048576.0
}

/// Report group of a block type.
fn group(t: u16) -> &'static str {
    match t {
        0x00..=0x03 => "road tiles 0x00-0x03",
        0x04 => "0x04 house numbers",
        0x0C | 0x0D | 0x0E | 0x0F => "names 0x0C-0x0F",
        0x06 | 0x10 | 0x11 => "POI 0x06/0x10/0x11",
        0x14..=0x16 | 0x1C..=0x1E => "layers 0x14-0x16,0x1C-0x1E",
        0x17..=0x19 | 0x1A | 0x1B => "TMC 0x17-0x1B",
        _ => "other (system, grids, ...)",
    }
}

/// What `country-space` finds before it adds the sizes up: which blocks each country reaches.
pub struct Attr<'a> {
    pub cx: Ctx<'a>,
    pub countries: Vec<Country>,
    /// sector -> bit mask of country indexes that reach the block by a link
    pub owner: HashMap<u32, u64>,
    /// road tiles nobody links to: the countries of the nearest linked tile (estimate)
    pub estimated: HashMap<u32, u64>,
    pub city_ok: u64,
    pub city_bad: u64,
    pub s_ok: u64,
    pub s_bad: u64,
    pub no_frame: u64,
}

pub fn attribute(disc: &Disc, jobs: usize) -> Attr<'_> {
    let (table, dbrel) = layout_table(&disc);
    let subrel = calibrate(&disc, &table, dbrel, be16(disc.raw(0, 2), 0x22));
    let mut blocks = HashMap::new();
    disc.walk_strict(|v, h| {
        blocks.insert(v as u32, ((h.bid & 0xFF) as u8, h.btype));
    });
    let cx = Ctx { disc, table, dbrel, subrel, blocks, cache: Default::default() };
    let total: u64 = cx.blocks.values().map(|b| b.0 as u64).sum();
    println!("INFO {} blocks, {} sectors ({:.0} MiB) in the DB files, DB-REL {dbrel}, subrel {subrel}", cx.blocks.len(), total, mib(total));

    let countries = read_countries(&cx);
    println!("INFO {} countries from the 0x0A blocks", countries.len());

    // tile -> its 0x04 block
    let mut tile04: HashMap<u32, u32> = HashMap::new();
    let b04: Vec<u32> = cx.blocks.iter().filter(|(_, b)| b.1 == 0x04).map(|(s, _)| *s).collect();
    for s in &b04 {
        if let Some(d) = cx.dec((*s << 8) | cx.blocks[s].0 as u32) {
            tile04.insert(be32(&d, 0x0C) >> 8, *s);
        }
    }
    println!("INFO {} 0x04 blocks, {} linked to a tile", b04.len(), tile04.len());

    // ownership: sector -> bit mask of country indexes
    let mut owner: HashMap<u32, u64> = HashMap::new();
    let mut trie_seen: Vec<HashSet<u32>> = vec![HashSet::new(); countries.len()];
    // A: 0x0D city tries down to the 0x0C leaf ranges (country, block, offset, count)
    let mut city_leaves: BTreeMap<u32, Vec<(usize, u16, u16)>> = BTreeMap::new();
    for (ci, c) in countries.iter().enumerate() {
        for root in &c.city_roots {
            for (b, off, cnt) in walk_trie(&cx, *root, &mut trie_seen[ci]) {
                city_leaves.entry(b).or_default().push((ci, off, cnt));
            }
        }
    }
    // B: the city records those ranges name: road-trie root, centre tile, POI ranges
    let mut road_roots: Vec<(usize, (u32, u16, u16))> = Vec::new();
    let mut poi_roots: Vec<(usize, (u32, u16, u16))> = Vec::new();
    let mut tile_marks: Vec<(usize, u32)> = Vec::new();
    for (ci, c) in countries.iter().enumerate() {
        poi_roots.extend(c.s3.iter().map(|r| (ci, *r)));
    }
    let (mut city_ok, mut city_bad) = (0u64, 0u64);
    for (bid, leaves) in &city_leaves {
        let Some(d) = cx.dec(*bid) else { continue };
        let (o1, n1) = (be16(&d, 12) as usize, be16(&d, 14) as usize);
        let (o3, n3) = (be16(&d, 20) as usize, be16(&d, 22) as usize);
        let (o5, n5) = (be16(&d, 28) as usize, be16(&d, 30) as usize);
        for &(ci, off, cnt) in leaves {
            mark(&mut owner, bid >> 8, ci);
            for i in 0..cnt as usize {
                let e = off as usize + 8 * i;
                if e + 8 > d.len() {
                    break;
                }
                let p = be16(&d, e + 6) as usize;
                // pointer into S1: a byte offset in the block, else a record index
                let o = if p >= o1 && (p - o1) % 24 == 0 && (p - o1) / 24 < n1 { p } else { o1 + 24 * p };
                if (o - o1) / 24 >= n1 || o + 24 > d.len() {
                    city_bad += 1;
                    continue;
                }
                city_ok += 1;
                road_roots.push((ci, (be32(&d, o), be16(&d, o + 4), be16(&d, o + 6))));
                let t = be32(&d, o + 0x0C);
                if t != 0 {
                    tile_marks.push((ci, t >> 8));
                }
                for r in range_records(&d, o3, n3, be16(&d, o + 8), be16(&d, o + 10)) {
                    poi_roots.push((ci, r));
                }
                for r in range_records(&d, o5, n5, be16(&d, o + 0x10), be16(&d, o + 0x12)) {
                    poi_roots.push((ci, r));
                }
            }
        }
    }
    println!("INFO {} 0x0C blocks reached by city ranges; {city_ok} city records resolved, {city_bad} pointers outside S1", city_leaves.len());
    // C: road-name tries down to 0x0E ranges, POI tries down to 0x10 blocks
    let mut street_leaves: BTreeMap<u32, Vec<(usize, u16, u16)>> = BTreeMap::new();
    let mut seen_roots: HashSet<(usize, u32, u16)> = HashSet::new();
    for (ci, r) in &road_roots {
        if cx.ty(r.0) != Some(0x0F) || !seen_roots.insert((*ci, r.0, r.1)) {
            continue;
        }
        for (b, off, cnt) in walk_trie(&cx, *r, &mut trie_seen[*ci]) {
            street_leaves.entry(b).or_default().push((*ci, off, cnt));
        }
    }
    let mut seen_poi: HashSet<(usize, u32, u16)> = HashSet::new();
    let mut poi_blocks: Vec<(usize, u32)> = Vec::new();
    for (ci, r) in &poi_roots {
        if cx.ty(r.0) != Some(0x11) || !seen_poi.insert((*ci, r.0, r.1)) {
            continue;
        }
        for (b, _, _) in walk_trie(&cx, *r, &mut trie_seen[*ci]) {
            poi_blocks.push((*ci, b >> 8));
        }
    }
    println!("INFO {} 0x0E blocks reached by street ranges, {} (country, 0x10 block) pairs", street_leaves.len(), poi_blocks.len());
    // D: the street records in those ranges: S0 D -> S1 record (+0 pointer to S2, +2 span) -> S2 link to a tile
    let (mut s_ok, mut s_bad) = (0u64, 0u64);
    for (bid, leaves) in &street_leaves {
        let Some(d) = cx.dec(*bid) else { continue };
        let base = cx.table[&0x05] as usize;
        let (o1, n1) = (be16(&d, base + 4) as usize, be16(&d, base + 6) as usize);
        let (o2, n2) = (be16(&d, base + 8) as usize, be16(&d, base + 10) as usize);
        let rec2 = cx.table[&0x42] as usize;
        for &(ci, off, cnt) in leaves {
            mark(&mut owner, bid >> 8, ci);
            for i in 0..cnt as usize {
                let e = off as usize + 8 * i;
                if e + 8 > d.len() {
                    break;
                }
                let p = be16(&d, e + 6) as usize;
                if p < o1 || (p - o1) % 6 != 0 || (p - o1) / 6 >= n1 || p + 4 > d.len() {
                    s_bad += 1;
                    continue;
                }
                let (q, span) = (be16(&d, p) as usize, d[p + 2] as usize);
                if q < o2 || (q - o2) % rec2 != 0 || (q - o2) / rec2 + span > n2 {
                    s_bad += 1;
                    continue;
                }
                s_ok += 1;
                for k in 0..span {
                    let l = q + rec2 * k + 16;
                    if l + 4 <= d.len() {
                        tile_marks.push((ci, be32(&d, l) >> 8));
                    }
                }
            }
        }
    }
    println!("INFO {s_ok} street records resolved to S2 runs, {s_bad} with an unusable pointer");
    // E: tiles, their 0x04 blocks, tries, POI blocks
    for (ci, t) in tile_marks {
        if cx.blocks.get(&t).map(|b| b.1) == Some(0x00) {
            mark(&mut owner, t, ci);
            if let Some(s) = tile04.get(&t) {
                mark(&mut owner, *s, ci);
            }
        }
    }
    for (ci, s) in poi_blocks {
        mark(&mut owner, s, ci);
    }
    for (ci, set) in trie_seen.iter().enumerate() {
        for s in set {
            mark(&mut owner, *s, ci);
        }
    }
    for (ci, c) in countries.iter().enumerate() {
        let n = owner.values().filter(|m| **m & (1u64 << ci) != 0).count();
        println!("INFO {:>2} {:<22} id {:#05x}: {} blocks reached", ci, c.name, c.cid, n);
    }

    // 0x18 TMC index blocks by the COUNTRY_ID of their 0x07 SECTION_1 record
    if let Some((&s7, _)) = cx.blocks.iter().find(|(_, b)| b.1 == 0x07) {
        if let Some(d) = cx.dec((s7 << 8) | cx.blocks[&s7].0 as u32) {
            let (o1, n1) = (be16(&d, 0x0C) as usize, be16(&d, 0x0E) as usize);
            for i in 0..n1 {
                let o = o1 + 20 * i;
                if o + 20 > d.len() {
                    break;
                }
                let (b, cid) = (be32(&d, o), be16(&d, o + 0x0A));
                if let Some(ci) = countries.iter().position(|c| c.cid == cid) {
                    if cx.ty(b) == Some(0x18) {
                        *owner.entry(b >> 8).or_default() |= 1u64 << ci;
                    }
                }
            }
        }
    }

    // estimate: road tiles nobody links to take the country of the nearest linked tile of the same type
    let tile_sectors: Vec<u32> = cx.blocks.iter().filter(|(_, b)| b.1 <= 0x03).map(|(s, _)| *s).collect();
    let (disc_r, table_r) = (cx.disc, &cx.table);
    let centres: Mutex<HashMap<u32, (i64, i64)>> = Mutex::new(HashMap::new());
    let next = AtomicUsize::new(0);
    std::thread::scope(|sc| {
        for _ in 0..jobs.max(1) {
            sc.spawn(|| {
                let mut local = Vec::new();
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(&s) = tile_sectors.get(i) else { break };
                    if let Some(d) = quietly(|| tile_data(disc_r, s, table_r, dbrel, subrel).1).ok().flatten() {
                        if let Some((x, y, w, h)) = quietly(|| tile_frame_full(&d, table_r)).ok().flatten() {
                            local.push((s, (x + w / 2, y + h / 2)));
                        }
                    }
                }
                centres.lock().unwrap().extend(local);
            });
        }
    });
    let centres = centres.into_inner().unwrap();
    const CELL: i64 = 1 << 24;
    let mut grid: HashMap<(i64, i64, u16), Vec<(i64, i64, u64)>> = HashMap::new();
    for (s, &(x, y)) in &centres {
        if let Some(&m) = owner.get(s) {
            grid.entry((x / CELL, y / CELL, cx.blocks[s].1)).or_default().push((x, y, m));
        }
    }
    let mut estimated: HashMap<u32, u64> = HashMap::new();
    let mut no_frame = 0u64;
    for &s in &tile_sectors {
        if owner.contains_key(&s) {
            continue;
        }
        let Some(&(x, y)) = centres.get(&s) else {
            no_frame += 1;
            continue;
        };
        let t = cx.blocks[&s].1;
        let (mut best, mut bd) = (0u64, i64::MAX);
        for r in 1..=8i64 {
            for gx in (x / CELL - r)..=(x / CELL + r) {
                for gy in (y / CELL - r)..=(y / CELL + r) {
                    if let Some(v) = grid.get(&(gx, gy, t)) {
                        for &(px, py, m) in v {
                            let dd = (px - x).abs().max((py - y).abs());
                            if dd < bd {
                                bd = dd;
                                best = m;
                            }
                        }
                    }
                }
            }
            if best != 0 && bd <= r * CELL {
                break;
            }
        }
        if best != 0 {
            estimated.insert(s, best);
        }
    }
    Attr { cx, countries, owner, estimated, city_ok, city_bad, s_ok, s_bad, no_frame }
}

pub fn run(path: &str, csv: Option<&str>, jobs: usize) -> i32 {
    let disc = match Disc::open(path) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    let Attr { cx, countries, owner, estimated, city_ok, city_bad, s_ok, s_bad, no_frame } = attribute(&disc, jobs);
    // tally
    #[derive(Default, Clone)]
    struct Row {
        linked: u64,
        estimated: u64,
        shared: u64,
    }
    let ncty = countries.len();
    let mut per: Vec<BTreeMap<&'static str, Row>> = vec![BTreeMap::new(); ncty];
    let mut shared: BTreeMap<&'static str, u64> = BTreeMap::new();
    let mut none: BTreeMap<&'static str, u64> = BTreeMap::new();
    let mut by_type: BTreeMap<u16, (u64, u64, u64, u64)> = BTreeMap::new(); // total, linked, estimated, none
    for (&s, &(len, t)) in &cx.blocks {
        let g = group(t);
        let len = len as u64;
        let e = by_type.entry(t).or_default();
        e.0 += len;
        match owner.get(&s) {
            Some(&m) if m.count_ones() == 1 => {
                per[m.trailing_zeros() as usize].entry(g).or_default().linked += len;
                e.1 += len;
            }
            Some(_) => {
                *shared.entry(g).or_default() += len;
                e.1 += len;
            }
            None => match estimated.get(&s) {
                Some(&m) if m.count_ones() == 1 => {
                    per[m.trailing_zeros() as usize].entry(g).or_default().estimated += len;
                    e.2 += len;
                }
                Some(_) => {
                    *shared.entry(g).or_default() += len;
                    e.2 += len;
                }
                None => {
                    *none.entry(g).or_default() += len;
                    e.3 += len;
                }
            },
        }
    }

    println!("\nPER BLOCK TYPE (sectors): total / reached from a country / estimated by position / not attributable");
    for (t, (a, l, e, n)) in &by_type {
        println!("  {t:#04x} {:<28} {a:>10} {l:>10} {e:>10} {n:>10}", group(*t));
    }
    let groups: Vec<&str> = ["road tiles 0x00-0x03", "0x04 house numbers", "names 0x0C-0x0F", "POI 0x06/0x10/0x11", "TMC 0x17-0x1B"].to_vec();
    println!("\nPER COUNTRY, MiB (linked + estimated): road tiles | house numbers | names | POI | TMC | total (of which estimated)");
    let mut order: Vec<usize> = (0..ncty).collect();
    let tot_c = |i: usize| per[i].values().map(|r| r.linked + r.estimated).sum::<u64>();
    order.sort_by_key(|&i| std::cmp::Reverse(tot_c(i)));
    let mut csvw = csv.and_then(|p| std::fs::File::create(p).ok());
    if let Some(f) = csvw.as_mut() {
        let _ = writeln!(f, "iso,country_id,name,group,linked_sectors,estimated_sectors");
    }
    for &i in &order {
        let c = &countries[i];
        let cell = |g: &str| {
            let r = per[i].get(g).cloned().unwrap_or_default();
            mib(r.linked + r.estimated)
        };
        let est: u64 = per[i].values().map(|r| r.estimated).sum();
        println!(
            "  {:<2} {:#05x} {:<20} {:>8.1} {:>8.1} {:>8.1} {:>8.1} {:>7.2} | {:>8.1} ({:.1} est.)",
            c.iso, c.cid, c.name, cell(groups[0]), cell(groups[1]), cell(groups[2]), cell(groups[3]), cell(groups[4]), mib(tot_c(i)), mib(est)
        );
        if let Some(f) = csvw.as_mut() {
            for (g, r) in &per[i] {
                let _ = writeln!(f, "{},{:#x},{},{},{},{}", c.iso, c.cid, c.name, g, r.linked, r.estimated);
            }
        }
    }
    println!("\nSHARED between countries (MiB): {}", shared.iter().map(|(g, n)| format!("{g}: {:.1}", mib(*n))).collect::<Vec<_>>().join("; "));
    println!("NOT ATTRIBUTABLE (MiB): {}", none.iter().map(|(g, n)| format!("{g}: {:.1}", mib(*n))).collect::<Vec<_>>().join("; "));
    println!("INFO road tiles without a decodable frame: {no_frame}");
    let attributed: u64 = owner.values().filter(|m| m.count_ones() == 1).count() as u64;
    println!("INFO {attributed} blocks attributed to exactly one country, {} shared", owner.values().filter(|m| m.count_ones() > 1).count());
    let ok = city_bad == 0 && s_bad == 0 && city_ok > 0 && s_ok > 0;
    println!("{} every city pointer lands in S1 ({city_ok} ok, {city_bad} bad) and every street pointer in an S2 run ({s_ok} ok, {s_bad} bad)", if ok { "PASS" } else { "FAIL" });
    if ok { 0 } else { 1 }
}

fn mark(owner: &mut HashMap<u32, u64>, s: u32, ci: usize) {
    *owner.entry(s).or_default() |= 1u64 << ci;
}

/// 12-byte records of a section (offset `so`, `n` records) named by `(off, cnt)`: `off` is a byte offset inside the
/// section when it falls on a record boundary there, else a record index.
fn range_records(d: &[u8], so: usize, n: usize, off: u16, cnt: u16) -> Vec<(u32, u16, u16)> {
    let (off, cnt) = (off as usize, cnt as usize);
    let first = if off >= so && (off - so) % 12 == 0 && (off - so) / 12 + cnt <= n { (off - so) / 12 } else { off };
    if first + cnt > n {
        return Vec::new();
    }
    (first..first + cnt)
        .filter(|k| so + 12 * k + 12 <= d.len())
        .map(|k| (be32(d, so + 12 * k), be16(d, so + 12 * k + 4), be16(d, so + 12 * k + 6)))
        .collect()
}
