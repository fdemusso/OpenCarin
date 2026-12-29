//! Spatial index `0x07` -> `0x08` -> `0x09` -> tiles, checked against every block of a disc: port of
//! `tools/verify/check_spatial_index.py` (02-geo.md 7.3), including the lookup at the centre of every tile
//! and the road-class parameter of the road layers (the Python needed `--cf1-rust` for the CF=1 tiles; here every tile is decoded).
use crate::disc::{be16, be32, bei32, quietly, Disc};
use crate::layout::Info;
use crate::tmcgeom::tile_data;
use std::collections::{BTreeMap, HashMap, HashSet};

const BBOX_AT: [(u16, usize); 11] = [(0x00, 0x44), (0x01, 0x44), (0x02, 0x44), (0x03, 0x44), (0x06, 0x10), (0x14, 0x20), (0x15, 0x20), (0x16, 0x20), (0x1C, 0x20), (0x1D, 0x20), (0x1E, 0x20)];
const DIR_OFFSET: usize = 0x14;
const DIR_RECORD_SIZE: usize = 28;
const DIR_RECORDS: usize = 12;

type Fail = BTreeMap<String, i64>;

fn add(f: &mut Fail, k: &str, n: i64) {
    *f.entry(k.to_string()).or_default() += n;
}

fn flag(f: &mut Fail, k: &str, c: bool) {
    add(f, k, c as i64);
}

fn gcd(a: i64, b: i64) -> i64 {
    let (mut a, mut b) = (a.abs(), b.abs());
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

struct Layer {
    index: usize,
    grid: u32,
    root: [i64; 4],
    params: [u16; 4],
}

/// the cell side and the entries of one `0x08` block
fn parse_grid_block(p: &[u8]) -> (i64, Vec<u32>, usize, usize) {
    let (off, cnt) = (be16(p, 8) as usize, be16(p, 10) as usize);
    (be32(p, 0x0C) as i64, (0..cnt).map(|i| be32(p, off + 4 * i)).collect(), off, cnt)
}

/// Claim 2 for the `0x08` run starting at `first`: (cell side, N, entries, run).
fn grid(root: [i64; 4], first: u32, p08: &HashMap<u32, Vec<u8>>, by_sector: &HashMap<u32, u32>, fail: &mut Fail) -> (i64, i64, Vec<u32>, Vec<u32>) {
    let side = parse_grid_block(&p08[&first]).0;
    let (n, rem) = ((root[2] - root[0]) / side, (root[2] - root[0]) % side);
    flag(fail, "0x08 cell side does not divide the root side", rem != 0);
    let (mut ents, mut run, mut cur) = (Vec::new(), Vec::new(), first);
    loop {
        let Some(p) = p08.get(&cur) else {
            add(fail, "0x08 run broken (next block not 0x08)", 1);
            break;
        };
        let (s, part, off, cnt) = parse_grid_block(p);
        flag(fail, "0x08 S0 not at +0x10", off != 0x10);
        flag(fail, "0x08 cell side differs within a run", s != side);
        flag(fail, "0x08 bytes after S0 not zero", p.get(off + 4 * cnt..).map_or(false, |t| t.iter().any(|&b| b != 0)));
        ents.extend(part);
        run.push(cur);
        if ents.len() as i64 >= n * n {
            break;
        }
        match by_sector.get(&((cur >> 8) + (cur & 0xFF))) {
            Some(&nb) => cur = nb,
            None => {
                add(fail, "0x08 run broken (next block not 0x08)", 1);
                break;
            }
        }
    }
    flag(fail, "0x08 run entries != N^2", ents.len() as i64 != n * n);
    (side, n, ents, run)
}

struct Node {
    item: i64,
    pointers: Vec<usize>,
    tiles: Vec<u32>,
    o0: usize,
    c0: usize,
    o1: usize,
    c1: usize,
}

impl Node {
    fn parse(p: &[u8]) -> Option<Node> {
        let (o0, c0, o1, c1) = (be16(p, 8) as usize, be16(p, 10) as usize, be16(p, 12) as usize, be16(p, 14) as usize);
        if o0 + 2 * c0 > p.len() || o1 + 4 * c1 > p.len() {
            return None;
        }
        Some(Node {
            item: be32(p, 0x10) as i64,
            pointers: (0..c0).map(|i| be16(p, o0 + 2 * i) as usize).collect(),
            tiles: (0..c1).map(|i| be32(p, o1 + 4 * i)).collect(),
            o0,
            c0,
            o1,
            c1,
        })
    }

    /// the tile an item points at
    fn tile(&self, j: usize) -> Option<u32> {
        let ptr = *self.pointers.get(j)?;
        if ptr == 0 || ptr < self.o1 {
            return None;
        }
        self.tiles.get((ptr - self.o1) / 4).copied()
    }
}

/// Returns (every check passed, one-line summary). Prints what the Python printed.
pub fn check(disc: &Disc, blocks: &HashMap<u32, Info>, table: &HashMap<u16, u16>, dbrel: u16, subrel: u16) -> (bool, String) {
    finish(&failures(disc, blocks, table, dbrel, subrel))
}

/// Every check by name with its number of failures (0 = passed).
fn failures(disc: &Disc, blocks: &HashMap<u32, Info>, table: &HashMap<u16, u16>, dbrel: u16, subrel: u16) -> Fail {
    let mut fail = Fail::new();
    let decode = |s: u32| quietly(|| tile_data(disc, s, table, dbrel, subrel).1).ok().flatten();
    let mut sectors: Vec<u32> = blocks.keys().copied().collect();
    sectors.sort_unstable();
    let bid = |s: u32| (s << 8) | blocks[&s].0 as u32;
    let by_sector: HashMap<u32, u32> = sectors.iter().map(|&s| (s, bid(s))).collect();
    let bbox_at: HashMap<u16, usize> = BBOX_AT.into_iter().collect();

    // collect
    let (mut p08, mut p09): (HashMap<u32, Vec<u8>>, HashMap<u32, Vec<u8>>) = (HashMap::new(), HashMap::new());
    let mut bbox: HashMap<u32, (u16, [i64; 4])> = HashMap::new();
    let mut heads: HashMap<u32, (u16, u8)> = HashMap::new();
    for &s in &sectors {
        let (len, t, cf, _) = blocks[&s];
        let b = (s << 8) | len as u32;
        heads.insert(b, (t, cf));
        if t == 0x08 || t == 0x09 {
            if let Some(d) = decode(s) {
                if t == 0x08 { &mut p08 } else { &mut p09 }.insert(b, d);
            }
        } else if let Some(&at) = bbox_at.get(&t) {
            // CF=1 blocks keep their prologue in plaintext, which holds the box; zlib blocks are inflated
            let head = if cf == 2 { decode(s) } else { Some(disc.raw(s as usize, 1).to_vec()) };
            match head {
                Some(h) if h.len() >= at + 16 => {
                    bbox.insert(b, (t, [bei32(&h, at) as i64, bei32(&h, at + 4) as i64, bei32(&h, at + 8) as i64, bei32(&h, at + 12) as i64]));
                }
                _ => add(&mut fail, "tile CF=1 bbox outside the plaintext prologue", 1),
            }
        }
    }
    println!("blocks: 0x08 {}, 0x09 {}, tiles {}", p08.len(), p09.len(), bbox.len());

    // 1. 0x07 layer directory
    let p07 = decode(3).expect("0x07 block");
    flag(&mut fail, "0x07 not DB-REL 34", dbrel != 34);
    let layers: Vec<Layer> = (0..DIR_RECORDS)
        .map(|i| {
            let r = DIR_OFFSET + DIR_RECORD_SIZE * i;
            Layer {
                index: i,
                grid: be32(&p07, r),
                root: [bei32(&p07, r + 4) as i64, bei32(&p07, r + 8) as i64, bei32(&p07, r + 12) as i64, bei32(&p07, r + 16) as i64],
                params: [be16(&p07, r + 20), be16(&p07, r + 22), be16(&p07, r + 24), be16(&p07, r + 26)],
            }
        })
        .collect();
    flag(&mut fail, "0x07 directory overruns S0", DIR_OFFSET + DIR_RECORDS * DIR_RECORD_SIZE > be16(&p07, 8) as usize);
    let mut roots: Vec<[i64; 4]> = Vec::new();
    let mut grid_layers: Vec<&Layer> = Vec::new();
    for l in &layers {
        match heads.get(&l.grid).map(|h| h.0) {
            Some(0x08) => {
                grid_layers.push(l);
                if !roots.contains(&l.root) {
                    roots.push(l.root);
                }
            }
            Some(0x1B) => flag(&mut fail, "0x07 0x1B record has a square or parameters", l.root.iter().any(|&x| x != 0) || l.params.iter().any(|&x| x != 0)),
            _ => add(&mut fail, "0x07 record points at neither 0x08 nor 0x1B", 1),
        }
    }
    // 9. the firmware's route to the directory
    let t = |k: u16| table.get(&k).copied();
    let sb = disc.raw(0, 1);
    let (s0_off, s0_cnt) = (be16(sb, 8) as usize, be16(sb, 10));
    let b07 = if s0_cnt != 0 { Some(be32(sb, s0_off)) } else { None };
    flag(&mut fail, "superblock S0[0] is not the 0x07 block", !matches!(b07, Some(b) if heads.get(&b).map(|h| h.0) == Some(0x07) && b >> 8 == 3));
    flag(&mut fail, "T[0x1E] != 8 (superblock S0 record)", t(0x1E) != Some(8));
    flag(&mut fail, "T[0x05] + T[0x1A] != directory offset", t(0x05).unwrap_or(0) as usize + t(0x1A).unwrap_or(0) as usize != DIR_OFFSET);
    flag(&mut fail, "T[0x18] != directory record size", t(0x18) != Some(DIR_RECORD_SIZE as u16));
    flag(&mut fail, "T[0x19] != 12 records + 16-byte trailer", t(0x19) != Some((DIR_RECORDS * DIR_RECORD_SIZE + 16) as u16));
    flag(&mut fail, "T[0x17] != 0x07 S0 offset", t(0x17) != Some(be16(&p07, 8)));
    flag(&mut fail, "0x07 roots differ", roots.len() != 1);
    flag(&mut fail, "0x07 root not square", roots.iter().any(|r| r[2] - r[0] != r[3] - r[1]));
    flag(&mut fail, "0x07 != 1 record pointing at 0x1B", layers.len() - grid_layers.len() != 1);
    let Some(&root) = roots.first() else {
        add(&mut fail, "0x07 has no 0x08 layer", 1);
        return fail;
    };

    // 2. 0x08 grids
    struct G {
        name: String,
        layer: Option<usize>,
        side: i64,
        n: i64,
        ents: Vec<u32>,
        run: usize,
    }
    let mut grids: Vec<G> = Vec::new();
    let mut in_run: HashSet<u32> = HashSet::new();
    for l in &grid_layers {
        let (side, n, ents, run) = grid(l.root, l.grid, &p08, &by_sector, &mut fail);
        grids.push(G { name: format!("L{}", l.index), layer: Some(l.index), side, n, ents, run: run.len() });
        in_run.extend(run);
    }
    let mut orphans: Vec<u32> = p08.keys().copied().filter(|b| !in_run.contains(b)).collect();
    orphans.sort_unstable();
    while let Some(&first) = orphans.first() {
        let (side, n, ents, run) = grid(root, first, &p08, &by_sector, &mut fail);
        println!("  0x08 run not in the directory: {first:#x}, {} blocks, {n}x{n} cells of {side}", run.len());
        grids.push(G { name: format!("orphan {first:#x}"), layer: None, side, n, ents, run: run.len() });
        let rs: HashSet<u32> = run.into_iter().collect();
        orphans.retain(|b| !rs.contains(b));
    }
    let mut seen9: HashMap<u32, usize> = HashMap::new();
    for g in &grids {
        for &e in g.ents.iter().filter(|&&e| e != 0) {
            *seen9.entry(e).or_default() += 1;
        }
    }
    add(&mut fail, "0x08 entry not a 0x09 block", seen9.keys().filter(|e| !p09.contains_key(e)).count() as i64);
    add(&mut fail, "0x09 in two 0x08 entries", seen9.values().filter(|&&c| c > 1).count() as i64);
    add(&mut fail, "0x09 block not in any grid", p09.keys().filter(|b| !seen9.contains_key(b)).count() as i64);
    let live9: HashSet<u32> = grids.iter().filter(|g| g.name.starts_with('L')).flat_map(|g| g.ents.iter().copied()).filter(|&e| e != 0).collect();
    println!("0x09: {} reached from 0x07, {} only from an unreferenced grid, {} on disc", live9.len(), seen9.len() - live9.len(), p09.len());

    // 3.-6. 0x09 layout, grid order, bboxes
    let mut cover: HashMap<(String, u32), Vec<(i64, i64, i64)>> = HashMap::new();
    let mut nodes: HashMap<(String, u32), HashSet<u32>> = HashMap::new();
    let mut tile_grid: HashMap<u32, HashSet<String>> = HashMap::new();
    let mut layer_tiles: Vec<(String, usize, u16, HashSet<u32>)> = Vec::new();
    for g in &grids {
        let (side, n) = (g.side, g.n);
        let (mut tiles, mut cells): (HashSet<u32>, usize) = (HashSet::new(), 0);
        for (k, &e) in g.ents.iter().enumerate() {
            let Some(p) = (if e != 0 { p09.get(&e) } else { None }) else { continue };
            cells += 1;
            let (ox, oy) = (root[0] + (k as i64 / n) * side, root[1] + (k as i64 % n) * side);
            let Some(node) = Node::parse(p) else {
                add(&mut fail, "0x09 S0 or S1 outside the block", 1);
                continue;
            };
            let s = node.item;
            let (q, rem) = if s != 0 { (side / s, side % s) } else { (0, 1) };
            let (o0, c0, o1, c1) = (node.o0, node.c0, node.o1, node.c1);
            flag(&mut fail, "0x09 S0 not at +0x14", o0 != 0x14);
            flag(&mut fail, "0x09 S1 not 4-aligned after S0", o1 != (o0 + 2 * c0 + 3) & !3);
            flag(&mut fail, "0x09 gap after S0 not zero", p.get(o0 + 2 * c0..o1).map_or(false, |t| t.iter().any(|&b| b != 0)));
            flag(&mut fail, "0x09 bytes after S1 not zero", p.get(o1 + 4 * c1..).map_or(false, |t| t.iter().any(|&b| b != 0)));
            flag(&mut fail, "0x09 item side does not divide cell side", rem != 0);
            flag(&mut fail, "0x09 count(S0) != (cell/item)^2", c0 as i64 != q * q);
            let nz: Vec<usize> = node.pointers.iter().copied().filter(|&v| v != 0).collect();
            flag(&mut fail, "0x09 pointer not an S1 entry", nz.iter().any(|&v| !(o1 <= v && v < o1 + 4 * c1) || (v - o1) % 4 != 0));
            let want: HashSet<usize> = (0..c1).map(|i| o1 + 4 * i).collect();
            flag(&mut fail, "0x09 S1 entry not pointed at", nz.iter().copied().collect::<HashSet<_>>() != want);
            flag(&mut fail, "0x09 S1 duplicate", node.tiles.iter().collect::<HashSet<_>>().len() != c1);
            let mut first_seen: Vec<usize> = Vec::new();
            for &v in &nz {
                if !first_seen.contains(&v) {
                    first_seen.push(v);
                }
            }
            let mut sorted = first_seen.clone();
            sorted.sort_unstable();
            flag(&mut fail, "0x09 S1 not in first-seen order", first_seen != sorted);
            let (mut g_, mut smallest) = (0i64, side);
            for &tl in &node.tiles {
                let Some(&(_, [x0, y0, x1, y1])) = bbox.get(&tl) else {
                    add(&mut fail, "0x09 S1 entry not a tile block", 1);
                    continue;
                };
                tiles.insert(tl);
                nodes.entry((g.name.clone(), tl)).or_default().insert(e);
                tile_grid.entry(tl).or_default().insert(g.name.clone());
                let (w, h) = (x1.min(ox + side) - x0.max(ox), y1.min(oy + side) - y0.max(oy));
                g_ = gcd(gcd(g_, gcd(w, h)), gcd(x0.max(ox) - ox, y0.max(oy) - oy));
                smallest = smallest.min(w).min(h);
            }
            flag(&mut fail, "0x09 item side != min clipped tile side", s != smallest);
            flag(&mut fail, "0x09 item side != gcd of clipped tile edges", s != g_);
            if s != smallest || s != g_ {
                println!(
                    "  0x09 {e:#x} ({} cell {},{}): item side {s}, {q}x{q} items; smallest clipped tile side {smallest}, gcd {g_}; {c1} tiles",
                    g.name,
                    k as i64 / n,
                    k as i64 % n
                );
            }
            if q > 0 {
                for j in 0..c0 {
                    if let Some(tl) = node.tile(j) {
                        cover.entry((g.name.clone(), tl)).or_default().push((ox + (j as i64 / q) * s, oy + (j as i64 % q) * s, s));
                    }
                }
            }
        }
        let mut types: BTreeMap<u16, usize> = BTreeMap::new();
        for tl in &tiles {
            *types.entry(bbox[tl].0).or_default() += 1;
        }
        flag(&mut fail, &format!("{}: more than one tile type", g.name), types.len() > 1);
        if let (Some(li), 1) = (g.layer, types.len()) {
            layer_tiles.push((g.name.clone(), li, *types.keys().next().unwrap(), tiles.clone()));
        }
        println!(
            "  {}: params {}, {} 0x08 blocks, {n}x{n} cells of {side}, {cells} non-empty, tiles {}",
            g.name,
            g.layer.map_or("-".to_string(), |i| format!("{:?}", layers[i].params)),
            g.run,
            types.iter().map(|(t, c)| format!("{t:#04x} x {c}")).collect::<Vec<_>>().join(", ")
        );
    }

    let mut exact = 0;
    for ((_, tl), items) in &cover {
        let [x0, y0, x1, y1] = bbox[tl].1;
        let ext = (items.iter().map(|i| i.0).min().unwrap(), items.iter().map(|i| i.1).min().unwrap(), items.iter().map(|i| i.0 + i.2).max().unwrap(), items.iter().map(|i| i.1 + i.2).max().unwrap());
        let disjoint = items.iter().map(|i| (i.0, i.1)).collect::<HashSet<_>>().len() == items.len();
        let area: i64 = items.iter().map(|i| i.2 * i.2).sum();
        let ok = ext == (x0, y0, x1, y1) && disjoint && area == (x1 - x0) * (y1 - y0);
        flag(&mut fail, "items of a tile != its bbox", !ok);
        exact += ok as usize;
    }
    let live: HashSet<u32> = cover.keys().filter(|(n, _)| n.starts_with('L')).map(|(_, t)| *t).collect();
    let split = nodes.values().filter(|v| v.len() > 1).count();
    let sides: HashMap<i64, i64> = (0..32).map(|k| ((root[2] - root[0]) >> k, k)).collect();
    let (mut ks, mut side98, mut off98): (BTreeMap<i64, usize>, usize, usize) = (BTreeMap::new(), 0, 0);
    for &(_, [x0, y0, x1, y1]) in bbox.values() {
        let (w, h) = (x1 - x0, y1 - y0);
        flag(&mut fail, "tile side not root / 2^k", !sides.contains_key(&w) || !sides.contains_key(&h));
        flag(&mut fail, "tile not 1:1 or 2:1", w != h && w != 2 * h && h != 2 * w);
        flag(&mut fail, "tile corner not on its own grid from the root", w == 0 || h == 0 || (x0 - root[0]) % w != 0 || (y0 - root[1]) % h != 0);
        *ks.entry(sides.get(&w.min(h)).copied().unwrap_or(-1)).or_default() += 1;
        side98 += (w % 98_304 != 0 || h % 98_304 != 0) as usize;
        off98 += (w % 98_304 != 0 || h % 98_304 != 0 || x0 % 98_304 != 0 || y0 % 98_304 != 0) as usize;
    }
    println!("tile short side = root / 2^k: {ks:?}; side not a multiple of 98,304: {side98}; off the 98,304 grid from (0, 0): {off98} / {}", bbox.len());
    add(&mut fail, "tile in two grids", tile_grid.values().filter(|v| v.len() > 1).count() as i64);
    add(&mut fail, "tile block not reached by any grid", bbox.keys().filter(|b| !tile_grid.contains_key(b)).count() as i64);
    println!("tiles: {} on disc, {} reached from 0x07, {} only from an unreferenced grid, {exact} item sets == bbox, {split} listed in more than one 0x09", bbox.len(), live.len(), tile_grid.len() - live.len());

    // 7. lookup at the centre of every live tile: the cell of the layer's grid, then the item of its 0x09
    let mut lookup_ok = 0usize;
    let mut live_layer: HashMap<u32, String> = HashMap::new();
    for (name, tl) in cover.keys() {
        if name.starts_with('L') {
            live_layer.insert(*tl, name.clone());
        }
    }
    let by_name: HashMap<&str, &G> = grids.iter().map(|g| (g.name.as_str(), g)).collect();
    for (tl, name) in &live_layer {
        let [x0, y0, x1, y1] = bbox[tl].1;
        let (cx, cy) = ((x0 + x1) / 2, (y0 + y1) / 2);
        let g = by_name[name.as_str()];
        let (kx, ky) = ((cx - root[0]).div_euclid(g.side), (cy - root[1]).div_euclid(g.side));
        let found = (|| {
            if kx < 0 || ky < 0 || kx >= g.n || ky >= g.n {
                return None;
            }
            let e = *g.ents.get((kx * g.n + ky) as usize)?;
            let node = Node::parse(p09.get(&e)?)?;
            let s = node.item;
            if s == 0 {
                return None;
            }
            let q = g.side / s;
            let (ox, oy) = (root[0] + kx * g.side, root[1] + ky * g.side);
            node.tile((((cx - ox) / s) * q + (cy - oy) / s) as usize)
        })();
        lookup_ok += (found == Some(*tl)) as usize;
    }
    add(&mut fail, "lookup at the centre != tile", (live_layer.len() - lookup_ok) as i64);
    println!("lookup: {lookup_ok} / {} tiles found at their centre", live_layer.len());

    // 10. parameter 0 of each road layer = the highest road class of its tiles
    for (name, li, ty, tiles) in &layer_tiles {
        if ![0x00u16, 0x01, 0x02, 0x03].contains(ty) {
            continue;
        }
        let rec = table[&if *ty == 0 { 0x08u16 } else { 0x09 }] as usize;
        let mut got: BTreeMap<i32, usize> = BTreeMap::new();
        for &tl in tiles {
            match decode(tl >> 8) {
                Some(p) => {
                    let (s4, n4) = (be16(&p, 8 + 16) as usize, be16(&p, 8 + 16 + 2) as usize);
                    let c = (0..n4).map(|i| (p[s4 + rec * i + 0x10] & 0x0F) as i32).max().unwrap_or(-1);
                    *got.entry(c).or_default() += 1;
                }
                None => add(&mut fail, "road tile not decoded (class check)", 1),
            }
        }
        let top = got.keys().copied().max().unwrap_or(-1);
        flag(&mut fail, "road layer param 0 != highest road class of its tiles", top != layers[*li].params[0] as i32);
        println!("  {name} ({ty:#04x}): param 0 = {}, highest class per tile {got:?}", layers[*li].params[0]);
    }
    let _ = subrel;
    fail
}

fn finish(fail: &Fail) -> (bool, String) {
    let bad: BTreeMap<&String, &i64> = fail.iter().filter(|(_, v)| **v != 0).collect();
    if bad.is_empty() {
        println!("failures: none");
        (true, "failures: none".into())
    } else {
        println!("failures: {bad:?}");
        (false, format!("failures: {bad:?}"))
    }
}

/// `discverify spatial-index <iso>`
pub fn run(path: &str, expect: &crate::expect::Counts) -> i32 {
    let disc = match Disc::open(path) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    let mut blocks: HashMap<u32, Info> = HashMap::new();
    for idx in 0..2 {
        let f = &disc.files[idx];
        crate::layout::walk_chain(disc.img.read(f, 0, f.size as usize), idx, &mut blocks);
    }
    let (table, dbrel) = crate::tmcgeom::layout_table(&disc);
    let subrel = crate::tmcgeom::calibrate(&disc, &table, dbrel, be16(disc.raw(0, 2), 0x22));
    let fail = failures(&disc, &blocks, &table, dbrel, subrel);
    finish(&fail);
    crate::expect::verdict(&fail.into_iter().filter(|(_, n)| *n != 0).collect(), expect)
}
