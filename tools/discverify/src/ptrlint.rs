//! Complete pointer lint of a disc image (`discverify lint`): every pointer of every block, resolved against the block it names.
//!
//! The catalog of what points where is `docs/carindb/13-pointer-catalog.md`; this file implements it. Two passes over the
//! whole disc: pass 1 decodes every block and keeps its section descriptors (plus the tile-edge twins and the tile ->
//! `0x04` links); pass 2 decodes every block again and resolves each pointer it holds: the BLOCK_ID (the block starts
//! there, has that length and that type), the offset (a record boundary of the section the pointer names, the run inside
//! it), the in-block string pointers, and the references that must point back. Last, which blocks nothing points at.
use crate::disc::{be16, be32, quietly, Disc};
use crate::layout::Info;
use crate::lint::Findings;
use crate::oracle00;
use crate::tmcgeom::tile_data;
use std::collections::{BTreeMap, HashMap, HashSet};

const ROAD: [u16; 4] = [0x00, 0x01, 0x02, 0x03];
/// every type a `0x09` cell can list
const TILES: [u16; 11] = [0x00, 0x01, 0x02, 0x03, 0x06, 0x14, 0x15, 0x16, 0x1C, 0x1D, 0x1E];
/// blocks whose decoded content nothing here reads (CF=1 layers with no BLOCK_ID inside; their own structure is `oracle-scale-layers`)
const NO_DECODE: [u16; 6] = [0x14, 0x15, 0x16, 0x1C, 0x1D, 0x1E];

#[derive(Clone)]
struct Meta {
    ty: u16,
    dlen: usize,
    desc: [(usize, usize); 16],
    /// 0x08: the cell side
    aux: u32,
}

fn u16at(d: &[u8], o: usize) -> usize {
    assert!(o + 2 <= d.len(), "read at {o} past the block ({} bytes)", d.len());
    be16(d, o) as usize
}

fn u32at(d: &[u8], o: usize) -> u32 {
    assert!(o + 4 <= d.len(), "read at {o} past the block ({} bytes)", d.len());
    be32(d, o)
}

/// a NUL-terminated string starts at `p`
fn is_str(d: &[u8], p: usize, text0: usize) -> bool {
    p < d.len() && p > 0 && (p == text0 || d[p - 1] == 0) && d[p..].contains(&0)
}

struct Ctx<'a> {
    blocks: &'a HashMap<u32, Info>,
    meta: HashMap<u32, Meta>,
    table: &'a HashMap<u16, u16>,
    f: Findings,
    refd: HashSet<u32>,
    /// road tile -> (own S6 offset, neighbour BLOCK_ID, neighbour offset), sorted by the first
    twins: HashMap<u32, Vec<(usize, u32, usize)>>,
    /// tile BLOCK_ID -> the 0x04 block that names it
    home04: HashMap<u32, u32>,
    /// 0x0C / 0x0E / 0x10 header chains: BLOCK_ID -> (next, previous)
    chain: HashMap<u32, (u32, u32)>,
    /// every reference that resolved, as (source sector << 32 | target sector); consecutive repeats are not kept
    edges: Vec<u64>,
    /// values resolved while reading the current block (for the census)
    seen: Vec<u32>,
    /// sector -> length of the block that starts there (0 = none)
    start_len: Vec<u8>,
    /// census by block type: (hits read big-endian, of them resolved by a check, hits read little-endian = null model)
    census: BTreeMap<u16, (u64, u64, u64)>,
    /// first unexplained hits by type: (block, offset)
    census_ex: BTreeMap<u16, Vec<(u32, usize)>>,
    /// unexplained hits per (type, section or 255 = header, column): (hits, records or blocks)
    cols: BTreeMap<(u16, usize, usize), (u64, u64)>,
    /// the types of the blocks those unexplained words name, per column
    col_types: BTreeMap<(u16, usize, usize), BTreeMap<u16, u64>>,
    types_of: HashMap<u32, u16>,
    col_ex: BTreeMap<(u16, usize, usize), Vec<(u32, usize, u32)>>,
    /// distinct values per column, up to 64
    col_distinct: BTreeMap<(u16, usize, usize), HashSet<u32>>,
}

impl Ctx<'_> {
    fn rec(&self, k: u16) -> usize {
        *self.table.get(&k).unwrap_or_else(|| panic!("RECORD_SIZE_TABLE lacks {k:#x}")) as usize
    }

    /// `bid` must start a block of one of the types `want` and have the length it names.
    fn resolve(&mut self, from: u32, bid: u32, want: &[u16]) -> Result<Meta, String> {
        match (self.blocks.get(&(bid >> 8)), self.meta.get(&(bid >> 8))) {
            (Some(b), Some(m)) if want.contains(&b.1) && b.0 as u32 == (bid & 0xFF) => {
                self.seen.push(bid);
                let e = ((self.f.cur as u64) << 32) | (bid >> 8) as u64;
                if self.edges.last() != Some(&e) {
                    self.edges.push(e);
                }
                Ok(m.clone())
            }
            (Some(b), _) => Err(format!(
                "block {from:#x} -> {bid:#x}: found type {:#04x} length {} (want {}, length {})",
                b.1,
                b.0,
                want.iter().map(|t| format!("{t:#04x}")).collect::<Vec<_>>().join("|"),
                bid & 0xFF
            )),
            _ => Err(format!("block {from:#x} -> {bid:#x}: no block starts there")),
        }
    }

    /// a BLOCK_ID with no offset
    fn refer(&mut self, what: &'static str, from: u32, bid: u32, want: &[u16]) -> Option<Meta> {
        match self.resolve(from, bid, want) {
            Ok(m) => {
                self.f.ok(what);
                Some(m)
            }
            Err(e) => {
                self.f.fail(what, e);
                None
            }
        }
    }

    /// (BLOCK_ID, offset, count): the offset is the start of record `k` of section `sec` (records of `rec` bytes, `extra` more
    /// records than the descriptor counts) and the run of `cnt` records stays inside it. `cnt` = 0 asks for the boundary only.
    #[allow(clippy::too_many_arguments)]
    fn at(&mut self, what: &'static str, from: u32, bid: u32, want: &[u16], sec: usize, rec: usize, extra: usize, off: usize, cnt: usize) {
        let m = match self.resolve(from, bid, want) {
            Ok(m) => m,
            Err(e) => return self.f.fail(what, e),
        };
        let (so, sc) = m.desc[sec];
        let n = sc + extra;
        if off < so || (off - so) % rec != 0 || (off - so) / rec + cnt.max(1) > n {
            return self.f.fail(what, format!("block {from:#x} -> {bid:#x} +{off}: S{sec} starts at {so}, {sc} records of {rec} B (+{extra}), run of {cnt}"));
        }
        self.f.ok(what);
    }

    /// pointer into this very block's section `sec`, `0` allowed when `zero`
    fn own(&mut self, what: &'static str, from: u32, m: &Meta, sec: usize, rec: usize, extra: usize, off: usize, cnt: usize, zero: bool) {
        if zero && off == 0 && cnt == 0 {
            return self.f.ok(what);
        }
        let (so, sc) = m.desc[sec];
        if off < so || (off - so) % rec != 0 || (off - so) / rec + cnt.max(1) > sc + extra {
            return self.f.fail(what, format!("block {from:#x} +{off}: S{sec} starts at {so}, {sc} records of {rec} B (+{extra}), run of {cnt}"));
        }
        self.f.ok(what);
    }

    fn string(&mut self, what: &'static str, from: u32, d: &[u8], p: usize, text0: usize, zero: bool) {
        if zero && p == 0 || is_str(d, p, text0) {
            self.f.ok(what);
        } else {
            self.f.fail(what, format!("block {from:#x}: {p} is not the start of a string (text from {text0}, block {} bytes)", d.len()));
        }
    }

    /// segment record size of a road tile type
    fn s4rec(&self, ty: u16) -> usize {
        self.rec(if ty == 0 { 0x08 } else { 0x09 })
    }
}

/// start of the string area of a decoded block: the end of its last section
fn text0(ty: u16, m: &Meta, c: &Ctx) -> usize {
    let end = |s: usize, r: usize| m.desc[s].0 + m.desc[s].1 * r;
    match ty {
        0x0E => end(2, c.rec(0x42)),
        0x10 => end(4, 8),
        // the last of S3 / S5 that is present ends the sections; a block with an S3 and no S5 has one more 12-byte record after S3
        0x0C => {
            let tail = if m.desc[5].1 > 0 { end(5, 12) } else if m.desc[3].1 > 0 { end(3, 12) + 12 } else { 0 };
            [end(0, 8), end(1, 24), tail].into_iter().max().unwrap()
        }
        0x0A => end(3, 12) + 12,
        0x07 => end(2, 22),
        _ => 0,
    }
}

/// A deliberate corruption used by `lint --selftest`: add `delta` to the `width`-byte big-endian value at `field` of record `rec`
/// (records of `rec_size` bytes) of section `sec` of the first block of type `ty` that has such a record; `sec` = 255 means the
/// absolute offset `field`. `expect` is the check that must report it.
pub struct Mutation {
    pub ty: u16,
    pub sec: usize,
    pub rec_size: usize,
    pub rec: usize,
    pub field: usize,
    pub width: usize,
    pub delta: i64,
    pub expect: &'static str,
}

const fn mu(ty: u16, sec: usize, rec_size: usize, rec: usize, field: usize, width: usize, delta: i64, expect: &'static str) -> Mutation {
    Mutation { ty, sec, rec_size, rec, field, width, delta, expect }
}

/// one corruption per class of pointer of the catalog (docs/carindb/13-pointer-catalog.md)
pub const BATTERY: &[Mutation] = &[
    mu(0x07, 255, 0, 0, 0x14, 4, 1, "0x07 layer directory -> 0x08 grid (0x1B for layer 8)"),
    mu(0x0B, 0, 12, 0, 0, 4, 1, "0x0B record -> 0x0A country records"),
    mu(0x0A, 0, 8, 0, 4, 4, 8, "0x0A S0 -> S1 country record"),
    mu(0x0A, 1, 56, 1, 4, 2, 1, "0x0A country -> 0x0D city trie records"),
    mu(0x0D, 0, 12, 0, 0, 4, 256, "0x0D trie record -> 0x0C (leaf) or 0x0D"),
    mu(0x0C, 0, 8, 0, 6, 2, 1, "0x0C S0 -> S1 city record"),
    mu(0x0C, 0, 8, 0, 0, 2, 1, "0x0C S0 city name"),
    mu(0x0C, 1, 24, 0, 0x0C, 4, 256, "0x0C city record -> segment of its 0x00 centre tile"),
    mu(0x0C, 3, 12, 0, 4, 2, 1, "0x0C S3 -> 0x11 POI trie records"),
    mu(0x0E, 2, 24, 0, 20, 2, 1, "0x0E S2 link -> run of segments of a 0x00 tile"),
    mu(0x0E, 2, 24, 1, 16, 4, 256, "0x0E S2 link -> run of segments of a 0x00 tile"),
    mu(0x0E, 0, 8, 0, 0, 2, 1, "0x0E S0 street name"),
    mu(0x0F, 0, 12, 0, 0, 4, 256, "0x0F trie record -> 0x0E (leaf) or 0x0F"),
    mu(0x11, 0, 12, 0, 0, 4, 256, "0x11 trie record -> 0x10 (leaf) or 0x11"),
    mu(0x04, 255, 0, 0, 12, 4, 256, "0x04 -> 0x00 tile"),
    mu(0x06, 0, 28, 0, 0, 4, 256, "0x06 POI -> index record of its 0x10 block"),
    mu(0x10, 4, 8, 0, 0, 4, 256, "0x10 S4 road link -> segment of a 0x00 tile"),
    mu(0x10, 0, 8, 0, 6, 2, 1, "0x10 S0 -> S1 detail"),
    mu(0x08, 0, 4, 0, 0, 4, 256, "0x08 grid entry -> 0x09 cell"),
    mu(0x09, 1, 4, 0, 0, 4, 256, "0x09 S1 -> tile"),
    mu(0x09, 0, 2, 0, 0, 2, 1, "0x09 item -> S1 tile entry"),
    mu(0x00, 6, 16, 0, 8, 4, 256, "S6 edge node twin -> S6 record of the neighbour tile"),
    mu(0x00, 6, 16, 1, 12, 2, 16, "S6 twin pointers return to this node"),
    mu(0x00, 10, 8, 0, 4, 2, 1, "S10 forbidden turn -> segment"),
    mu(0x00, 13, 8, 0, 4, 2, 1, "S13 mark -> segment"),
    mu(0x00, 255, 0, 0, 0, 4, 256, "road tile holds its own BLOCK_ID at +0"),
    mu(0x00, 255, 0, 0, 0x58, 4, 256, "road tile parent (+0x58) -> coarse tile"),
    mu(0x00, 255, 0, 0, 0x54, 4, 256, "road tile +0x54 = the 0x04 block that names it"),
    mu(0x00, 4, 32, 0, 0, 2, 2, "road tile in-block: S4 node pointers"),
    mu(0x00, 9, 8, 0, 0, 4, 256, "S9 neighbour -> tile"),
    mu(0x03, 8, 4, 0, 0, 4, 256, "S8 level grid -> tile one level down"),
    mu(0x17, 255, 0, 0, 0x0C, 4, 256, "0x17/0x19 chain next"),
    mu(0x18, 0, 8, 0, 0, 4, 256, "0x18 S0 -> 0x17 block"),
    mu(0x19, 0, 40, 0, 4, 4, 256, "0x19 record -> segment of its 0x00 tile"),
    mu(0x1A, 0, 8, 0, 0, 4, 256, "0x1A S0 -> 0x19 block"),
    mu(0x1B, 255, 0, 0, 0x0C, 4, 256, "0x1B root -> 0x1A"),
    mu(0x13, 255, 0, 0, 0x32, 2, 1, "0x13 text pointer (offset, length with the NUL)"),
    mu(0x07, 1, 20, 0, 8, 2, 1, "0x07 S1 country name"),
    mu(0x02, 4, 26, 0, 0, 2, 2, "coarse tile in-block: S4 node pointers"),
    mu(0x0E, 1, 6, 0, 0, 2, 2, "0x0E S1 -> S2 link run"),
    mu(0x0E, 0, 8, 0, 6, 2, 1, "0x0E S0 -> S1 entry"),
    mu(0x0C, 0, 8, 0, 4, 2, 1, "0x0C S0 post town"),
    mu(0x0E, 255, 0, 0, 0x28, 4, 256, "parcel header +0x28 next block of the chain"),
    mu(0x17, 0, 100, 0, 0x28, 4, 256, "0x17 location -> segment of a 0x00 tile"),
];

pub struct Out {
    pub f: Findings,
    /// blocks nothing reachable from the superblock points at, by type
    pub orphans: BTreeMap<u16, u64>,
    pub reach: HashSet<u32>,
    /// the block each mutation was applied to
    pub chosen: Vec<Option<u32>>,
    pub census: BTreeMap<u16, (u64, u64, u64)>,
    pub census_ex: BTreeMap<u16, Vec<(u32, usize)>>,
    pub cols: BTreeMap<(u16, usize, usize), (u64, u64)>,
    pub col_types: BTreeMap<(u16, usize, usize), BTreeMap<u16, u64>>,
    pub col_ex: BTreeMap<(u16, usize, usize), Vec<(u32, usize, u32)>>,
    pub col_distinct: BTreeMap<(u16, usize, usize), usize>,
}

pub fn check(disc: &Disc, blocks: &HashMap<u32, Info>, table: &HashMap<u16, u16>, dbrel: u16, subrel: u16, muts: &[Mutation]) -> Out {
    let mut c = Ctx { blocks, meta: HashMap::new(), table, f: Findings::default(), refd: HashSet::new(), twins: HashMap::new(), home04: HashMap::new(), chain: HashMap::new(), edges: Vec::new(), seen: Vec::new(), start_len: Vec::new(), census: BTreeMap::new(), census_ex: BTreeMap::new(), cols: BTreeMap::new(), col_types: BTreeMap::new(), types_of: blocks.iter().map(|(s, b)| (*s, b.1)).collect(), col_ex: BTreeMap::new(), col_distinct: BTreeMap::new() };
    let mut sectors: Vec<(u32, u8, u16)> = blocks.iter().map(|(s, b)| (*s, b.0, b.1)).collect();
    sectors.sort_unstable();
    let chosen: std::cell::RefCell<Vec<Option<u32>>> = std::cell::RefCell::new(vec![None; muts.len()]);
    let decode = |s: u32, t: u16, first: bool| {
        let mut r = quietly(|| tile_data(disc, s, table, dbrel, subrel).1);
        if let Ok(Some(d)) = r.as_mut() {
            for (i, mu) in muts.iter().enumerate().filter(|(_, mu)| mu.ty == t) {
                let (off, cnt) = if mu.sec == 255 { (0, usize::MAX) } else { (be16(d, 8 + 4 * mu.sec) as usize, be16(d, 10 + 4 * mu.sec) as usize) };
                if first && chosen.borrow()[i].is_none() && cnt > mu.rec && (mu.sec == 255 || off + mu.rec_size * (mu.rec + 1) <= d.len()) {
                    chosen.borrow_mut()[i] = Some(s);
                }
                if chosen.borrow()[i] == Some(s) {
                    let pos = if mu.sec == 255 { mu.field } else { off + mu.rec_size * mu.rec + mu.field };
                    let mut v = 0i64;
                    for k in 0..mu.width {
                        v = (v << 8) | d[pos + k] as i64;
                    }
                    v = v.wrapping_add(mu.delta);
                    for k in 0..mu.width {
                        d[pos + k] = (v >> (8 * (mu.width - 1 - k))) as u8;
                    }
                }
            }
        }
        r
    };

    // pass 1: sections, twins, 0x04 -> tile
    for &(s, len, t) in &sectors {
        let mut m = Meta { ty: t, dlen: 0, desc: [(0, 0); 16], aux: 0 };
        if !NO_DECODE.contains(&t) && t != 0x12 {
            match decode(s, t, true) {
                Ok(Some(d)) => {
                    m.dlen = d.len();
                    for i in 0..16 {
                        if 12 + 4 * i <= d.len() {
                            m.desc[i] = (be16(&d, 8 + 4 * i) as usize, be16(&d, 10 + 4 * i) as usize);
                        }
                    }
                    if t == 0x08 && d.len() >= 0x10 {
                        m.aux = be32(&d, 0x0C);
                    }
                    let bid = (s << 8) | len as u32;
                    if ROAD.contains(&t) {
                        let (o, n) = m.desc[6];
                        let rec = *table.get(&0x06).unwrap_or(&16) as usize;
                        if n > 0 && o + n * rec <= d.len() {
                            let mut v: Vec<(usize, u32, usize)> = (0..n).map(|i| (o + rec * i, be32(&d, o + rec * i + 8), be16(&d, o + rec * i + 12) as usize)).collect();
                            v.sort_unstable();
                            c.twins.insert(bid, v);
                        }
                    }
                    if matches!(t, 0x0C | 0x0E | 0x10) && d.len() >= 0x30 {
                        c.chain.insert(bid, (be32(&d, 0x28), be32(&d, 0x2C)));
                    }
                    if t == 0x04 && d.len() >= 0x10 {
                        c.home04.insert(be32(&d, 0x0C), bid);
                    }
                }
                _ => c.f.fail("block decodes", format!("sector {s:#x} type {t:#04x}: no decoded data")),
            }
        }
        c.meta.insert(s, m);
    }

    let top = blocks.keys().copied().max().unwrap_or(0) as usize + 1;
    c.start_len = vec![0u8; top];
    for (&s, b) in blocks.iter() {
        c.start_len[s as usize] = b.0;
    }

    // pass 2: every pointer
    for &(s, len, t) in &sectors {
        if NO_DECODE.contains(&t) || t == 0x12 {
            continue;
        }
        let bid = (s << 8) | len as u32;
        let d = match decode(s, t, false) {
            Ok(Some(d)) => d,
            _ => continue,
        };
        let m = c.meta[&s].clone();
        c.f.cur = s;
        c.seen.clear();
        let had_error = quietly(|| block(&mut c, bid, t, &m, &d)).is_err();
        census(&mut c, s, t, &m, &d);
        if had_error {
            c.f.fail("block read without leaving its bounds", format!("block {bid:#x} type {t:#04x}: a pointer or section ran past the block"));
        }
    }

    // the superblock: service BLOCK_IDs, section 0 and the BLOCK_MAP (first, last and spatial index of every type)
    c.f.cur = 0;
    let sb = disc.raw(0, 2).to_vec();
    for (f, want, what) in [(0x0Cusize, 0x0Bu16, "superblock -> 0x0B index"), (0x44, 0x0B, "superblock -> 0x0B index"), (0x14, 0x13, "superblock -> 0x13 CD info"), (0x60, 0x07, "superblock S0 -> 0x07 country info")] {
        c.refer(what, 0, be32(&sb, f), &[want]);
    }
    let (mo, mn) = (be16(&sb, 0x4C) as usize, be16(&sb, 0x4E) as usize);
    for i in 0..mn {
        let r = mo + 16 * i;
        let bt = be16(&sb, r);
        let idx = be32(&sb, r + 4);
        if idx != 0 {
            c.refer("BLOCK_MAP -> spatial index 0x08", 0, idx, &[0x08]);
        }
        c.refer("BLOCK_MAP -> first block of its type", 0, be32(&sb, r + 8), &[bt]);
        c.refer("BLOCK_MAP -> last block of its type", 0, be32(&sb, r + 12), &[bt]);
    }

    // reachability: from the superblock over every reference that resolved
    c.edges.sort_unstable();
    c.edges.dedup();
    let mut reach: HashSet<u32> = HashSet::new();
    let mut stack: Vec<u32> = vec![0];
    reach.insert(0);
    while let Some(x) = stack.pop() {
        let lo = c.edges.partition_point(|&e| e < (x as u64) << 32);
        for &e in &c.edges[lo..] {
            if (e >> 32) as u32 != x {
                break;
            }
            let y = e as u32;
            if reach.insert(y) {
                stack.push(y);
            }
        }
    }
    let mut orphans: BTreeMap<u16, u64> = BTreeMap::new();
    for (&s, b) in blocks.iter() {
        if !reach.contains(&s) {
            *orphans.entry(b.1).or_default() += 1;
        }
    }
    Out { f: c.f, orphans, reach, chosen: chosen.into_inner(), census: c.census, census_ex: c.census_ex, cols: c.cols, col_types: c.col_types, col_ex: c.col_ex, col_distinct: c.col_distinct.into_iter().map(|(k, v)| (k, v.len())).collect() }
}

/// (section, record size) of the sections of a block type, for the column analysis of the census
fn sections_of(t: u16, c: &Ctx) -> Vec<(usize, usize)> {
    match t {
        0x00 => vec![(0, 10), (1, 10), (2, 10), (3, 4), (4, c.rec(0x08)), (5, 8), (6, 16), (7, 6), (8, 4), (9, 8), (10, 8), (11, 6), (12, 6), (13, 8), (14, 4)],
        0x01..=0x03 => vec![(0, 10), (1, 10), (2, 10), (3, 4), (4, c.rec(0x09)), (5, 8), (6, 16), (7, 6), (8, 4), (9, 8), (10, 8), (11, 6), (12, 6), (13, 8), (14, 4)],
        0x04 => vec![(0, 10)],
        0x06 => vec![(0, c.rec(0x32))],
        0x07 => vec![(0, 6), (1, 20), (2, 22)],
        0x08 => vec![(0, 4)],
        0x09 => vec![(0, 2), (1, 4)],
        0x0A => vec![(0, 8), (1, 56), (3, 12)],
        0x0B | 0x0D | 0x0F | 0x11 => vec![(0, 12)],
        0x0C => vec![(0, 8), (1, 24), (3, 12), (5, 12)],
        0x0E => vec![(0, 8), (1, c.rec(0x41)), (2, c.rec(0x42))],
        0x10 => vec![(0, 8), (1, c.rec(0x2f)), (4, 8)],
        0x17 => vec![(0, c.rec(0x46))],
        0x18 | 0x1A => vec![(0, 8)],
        0x19 => vec![(0, 40)],
        _ => vec![],
    }
}

/// Completeness test that does not depend on the catalog: every 4 bytes of a decoded block (2-byte steps) that read, big-endian,
/// as the BLOCK_ID of a block that exists, and whether a check resolved that value in this block. The same read little-endian is
/// the null model: what random data would give.
fn census(c: &mut Ctx, s: u32, t: u16, m: &Meta, d: &[u8]) {
    let secs: Vec<(usize, usize, usize, usize)> = sections_of(t, c).into_iter().map(|(i, r)| (i, m.desc[i].0, m.desc[i].1 + 1, r)).filter(|x| x.2 > 1 && x.1 > 0).collect();
    let first_sec = secs.iter().map(|x| x.1).min().unwrap_or(d.len());
    for &(i, _, n, r) in &secs {
        for col in (0..r).step_by(2) {
            c.cols.entry((t, i, col)).or_default().1 += (n - 1) as u64;
        }
    }
    for col in (8..first_sec.min(d.len())).step_by(2) {
        c.cols.entry((t, 255, col)).or_default().1 += 1;
    }
    let valid = |v: u32| -> bool { c.start_len.get((v >> 8) as usize).map_or(false, |&l| l != 0 && l as u32 == (v & 0xFF)) };
    let (mut be, mut done, mut le) = (0u64, 0u64, 0u64);
    let mut ex: Vec<(u32, usize)> = Vec::new();
    let mut o = 0;
    while o + 4 <= d.len() {
        let w = [d[o], d[o + 1], d[o + 2], d[o + 3]];
        if valid(u32::from_be_bytes(w)) {
            be += 1;
            if c.seen.contains(&u32::from_be_bytes(w)) || o < 4 {
                done += 1;
            } else {
                if ex.len() < 3 {
                    ex.push((s, o));
                }
                // which column of which section the unexplained word starts in. A word whose bits 8..15 are zero names a sector that is a
                // multiple of 256: one pointer in 256, and the shape of a (u16, small u16) pair, so it says nothing about a column
                let key = if u32::from_be_bytes(w) & 0xFF00 == 0 { None } else { match secs.iter().find(|x| o >= x.1 && o < x.1 + (x.2 - 1) * x.3) {
                    Some(&(i, off, _, r)) => Some((t, i, (o - off) % r / 2 * 2)),
                    None if o < first_sec => Some((t, 255, o / 2 * 2)),
                    None => None,
                } };
                if let Some(k) = key {
                    c.cols.entry(k).or_default().0 += 1;
                    let tt = c.types_of.get(&(u32::from_be_bytes(w) >> 8)).copied().unwrap_or(0xFFFF);
                    *c.col_types.entry(k).or_default().entry(tt).or_default() += 1;
                    let dset = c.col_distinct.entry(k).or_default();
                    if dset.len() < 64 {
                        dset.insert(u32::from_be_bytes(w));
                    }
                    let e = c.col_ex.entry(k).or_default();
                    if e.len() < 3 {
                        e.push((s, o, u32::from_be_bytes(w)));
                    }
                }
            }
        }
        if valid(u32::from_le_bytes(w)) {
            le += 1;
        }
        o += 2;
    }
    let e = c.census.entry(t).or_default();
    e.0 += be;
    e.1 += done;
    e.2 += le;
    if !ex.is_empty() {
        let v = c.census_ex.entry(t).or_default();
        if v.len() < 6 {
            v.extend(ex);
        }
    }
}

fn block(c: &mut Ctx, bid: u32, t: u16, m: &Meta, d: &[u8]) {
    let t0 = text0(t, m, c);
    if matches!(t, 0x0C | 0x0E | 0x10) {
        // the parcels of one type form a doubly linked chain: +0x28 next, +0x2C previous
        let (next, prev) = (u32at(d, 0x28), u32at(d, 0x2C));
        if next != 0 && c.refer("parcel header +0x28 next block of the chain", bid, next, &[t]).is_some() {
            let back = c.chain.get(&next).map(|x| x.1);
            if back == Some(bid) {
                c.f.ok("parcel chain: next.previous = this block");
            } else {
                c.f.fail("parcel chain: next.previous = this block", format!("block {bid:#x}: next {next:#x} has previous {back:x?}"));
            }
        }
        if prev != 0 && c.refer("parcel header +0x2C previous block of the chain", bid, prev, &[t]).is_some() {
            let fwd = c.chain.get(&prev).map(|x| x.0);
            if fwd == Some(bid) {
                c.f.ok("parcel chain: previous.next = this block");
            } else {
                c.f.fail("parcel chain: previous.next = this block", format!("block {bid:#x}: previous {prev:#x} has next {fwd:x?}"));
            }
        }
    }
    match t {
        0x13 => {
            // two label strings (offset, length with the NUL) and the build-info text, named by u16 pairs
            for (o, l) in [(0x14usize, 0x16usize), (0x18, 0x1A), (0x32, 0x34)] {
                let (so, sl) = (u16at(d, o), u16at(d, l));
                if so + sl <= d.len() && sl > 0 && d[so + sl - 1] == 0 && !d[so..so + sl - 1].contains(&0) {
                    c.f.ok("0x13 text pointer (offset, length with the NUL)");
                } else {
                    c.f.fail("0x13 text pointer (offset, length with the NUL)", format!("block {bid:#x}: text at {so} length {sl} in {} bytes", d.len()));
                }
            }
        }
        0x07 => {
            let (o0, n0) = m.desc[0];
            for i in 0..n0 {
                c.string("0x07 S0 category name", bid, d, u16at(d, o0 + 6 * i + 2), t0, false);
            }
            let (o1c, n1c) = m.desc[1];
            for i in 0..n1c {
                let r = o1c + 20 * i;
                c.string("0x07 S1 country name", bid, d, u16at(d, r + 8), t0, false);
                let (lo, lc) = (u16at(d, r + 0x10), u16at(d, r + 0x12));
                if lo + 2 * lc <= d.len() {
                    c.f.ok("0x07 S1 COUNTRY_ID list inside the block");
                } else {
                    c.f.fail("0x07 S1 COUNTRY_ID list inside the block", format!("block {bid:#x}: list at {lo}, {lc} entries"));
                }
            }
            c.string("0x07 trailer string (+0x170)", bid, d, u16at(d, 0x170), t0, false);
            for i in 0..12 {
                let b = u32at(d, 0x14 + 28 * i);
                if b != 0 {
                    c.refer("0x07 layer directory -> 0x08 grid (0x1B for layer 8)", bid, b, &[if i == 8 { 0x1B } else { 0x08 }]);
                }
            }
            let (o1, n1) = (u16at(d, 0x0C), u16at(d, 0x0E));
            for i in 0..n1 {
                c.refer("0x07 S1 -> 0x18 TMC table index", bid, u32at(d, o1 + 20 * i), &[0x18]);
            }
            // a layer's grid is the run of physically consecutive 0x08 blocks from the directory's BLOCK_ID that holds N x N entries
            for i in 0..12 {
                let r = 0x14 + 28 * i;
                let (b, x0, x1) = (u32at(d, r), u32at(d, r + 4) as i32, u32at(d, r + 12) as i32);
                if b == 0 || x1 == x0 {
                    continue;
                }
                let cell = c.meta.get(&(b >> 8)).map_or(0, |m| m.aux) as i64;
                if cell == 0 {
                    continue;
                }
                let n = (x1 as i64 - x0 as i64) / cell;
                let (mut s, mut acc) = (b >> 8, 0i64);
                while acc < n * n {
                    match (c.blocks.get(&s).copied(), c.meta.get(&s).cloned()) {
                        (Some(bl), Some(mt)) if bl.1 == 0x08 && mt.aux as i64 == cell => {
                            c.edges.push(((c.f.cur as u64) << 32) | s as u64);
                            acc += mt.desc[0].1 as i64;
                            s += bl.0 as u32;
                        }
                        _ => break,
                    }
                }
                if acc == n * n {
                    c.f.ok("0x07 layer grid = run of 0x08 blocks holding N x N cells");
                } else {
                    c.f.fail("0x07 layer grid = run of 0x08 blocks holding N x N cells", format!("layer {i}: {acc} entries in the run from {b:#x}, want {} (N = {n})", n * n));
                }
            }
            let b = u32at(d, 0x168);
            if b != 0 {
                c.refer("0x07 trailer BLOCK_ID (+0x168)", bid, b, &[0x00, 0x01, 0x02, 0x03, 0x04, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11]);
            }
        }
        0x0B => {
            let (o, n) = (u16at(d, 8), u16at(d, 10));
            for i in 0..n {
                let r = o + 12 * i;
                c.at("0x0B record -> 0x0A country records", bid, u32at(d, r), &[0x0A], 0, 8, 0, u16at(d, r + 6), u16at(d, r + 8));
            }
        }
        0x0A => {
            let (o0, n0) = m.desc[0];
            let (o1, n1) = m.desc[1];
            for i in 0..n0 {
                let r = o0 + 8 * i;
                c.string("0x0A S0 country name", bid, d, u16at(d, r), t0, false);
                let rec_off = u32at(d, r + 4) as usize;
                c.own("0x0A S0 -> S1 country record", bid, m, 1, 56, 0, rec_off, 0, false);
            }
            for i in 0..n1 {
                let r = o1 + 56 * i;
                let (cb, cid) = (u32at(d, r), u16at(d, r + 0x28));
                if cid != 0x400 && cb != 0 {
                    c.at("0x0A country -> 0x0D city trie records", bid, cb, &[0x0D], 0, 12, 0, u16at(d, r + 4), u16at(d, r + 6));
                }
                c.own("0x0A country -> S3 POI trie roots", bid, m, 3, 12, 0, u16at(d, r + 0x18), u16at(d, r + 0x1A), true);
            }
            let (o3, n3) = m.desc[3];
            for i in 0..n3 {
                let r = o3 + 12 * i;
                c.at("0x0A S3 -> 0x11 POI trie records", bid, u32at(d, r), &[0x11], 0, 12, 0, u16at(d, r + 4), u16at(d, r + 6));
            }
        }
        0x0D | 0x0F | 0x11 => {
            let (off, cnt) = m.desc[0];
            let what = match t {
                0x0D => "0x0D trie record -> 0x0C (leaf) or 0x0D",
                0x0F => "0x0F trie record -> 0x0E (leaf) or 0x0F",
                _ => "0x11 trie record -> 0x10 (leaf) or 0x11",
            };
            for i in 0..cnt {
                let o = off + 12 * i;
                let (b, leaf, ro, rc) = (u32at(d, o), d[o + 5], u16at(d, o + 6), u16at(d, o + 8));
                if leaf == 1 {
                    c.at(what, bid, b, &[t - 1], 0, 8, 0, ro, rc);
                } else {
                    c.at(what, bid, b, &[t], 0, 12, 0, ro, rc);
                }
            }
        }
        0x0C => {
            let (o0, n0) = m.desc[0];
            let (o1, n1) = m.desc[1];
            for i in 0..n0 {
                let r = o0 + 8 * i;
                c.string("0x0C S0 city name", bid, d, u16at(d, r), t0, false);
                c.string("0x0C S0 post town", bid, d, u16at(d, r + 4), t0, true);
                c.own("0x0C S0 -> S1 city record", bid, m, 1, 24, 0, u16at(d, r + 6), 0, false);
            }
            for i in 0..n1 {
                let r = o1 + 24 * i;
                let rb = u32at(d, r);
                if rb != 0 {
                    c.at("0x0C city record -> 0x0F road trie records", bid, rb, &[0x0F], 0, 12, 0, u16at(d, r + 4), u16at(d, r + 6));
                }
                c.own("0x0C city record -> S3 POI ranges", bid, m, 3, 12, 0, u16at(d, r + 8), u16at(d, r + 10), true);
                let tl = u32at(d, r + 0x0C);
                if tl != 0 {
                    let s4 = c.s4rec(0x00);
                    c.at("0x0C city record -> segment of its 0x00 centre tile", bid, tl, &[0x00], 4, s4, 1, u16at(d, r + 0x10), 0);
                }
            }
            for (sec, what) in [(3usize, "0x0C S3 -> 0x11 POI trie records"), (5, "0x0C S5 -> 0x11 POI trie records")] {
                let (o, n) = m.desc[sec];
                for i in 0..n {
                    let r = o + 12 * i;
                    let b = u32at(d, r);
                    if b != 0 {
                        c.at(what, bid, b, &[0x11], 0, 12, 0, u16at(d, r + 4), u16at(d, r + 6));
                    }
                    if sec == 3 {
                        let v = u16at(d, r + 10);
                        if m.desc[5].1 == 0 {
                            // no S5: every BRANDS holds one value
                            if v == u16at(d, o + 10) {
                                c.f.ok("0x0C S3 brands -> S5 record");
                            } else {
                                c.f.fail("0x0C S3 brands -> S5 record", format!("block {bid:#x}: no S5 but BRANDS differs ({v} and {})", u16at(d, o + 10)));
                            }
                        } else {
                            c.own("0x0C S3 brands -> S5 record", bid, m, 5, 12, 1, v, 0, false);
                        }
                    } else {
                        c.string("0x0C S5 brand name", bid, d, u16at(d, r + 8), t0, true);
                    }
                }
            }
        }
        0x0E => {
            let (o0, n0) = m.desc[0];
            let (o1, n1) = m.desc[1];
            let (o2, n2) = m.desc[2];
            let (r1, r2) = (c.rec(0x41), c.rec(0x42));
            for i in 0..n0 {
                let r = o0 + 8 * i;
                c.string("0x0E S0 street name", bid, d, u16at(d, r), t0, false);
                c.string("0x0E S0 locality", bid, d, u16at(d, r + 4), t0, true);
                c.own("0x0E S0 -> S1 entry", bid, m, 1, r1, 0, u16at(d, r + 6), 0, false);
            }
            for i in 0..n1 {
                let r = o1 + r1 * i;
                let span = d[r + 2] as usize;
                c.own("0x0E S1 -> S2 link run", bid, m, 2, r2, 0, u16at(d, r), span.max(1), false);
            }
            let s4 = c.s4rec(0x00);
            for i in 0..n2 {
                let r = o2 + r2 * i;
                c.at("0x0E S2 link -> run of segments of a 0x00 tile", bid, u32at(d, r + 16), &[0x00], 4, s4, 0, u16at(d, r + 20), u16at(d, r + 22));
            }
        }
        0x04 => {
            let tb = u32at(d, 0x0C);
            if let Some(tm) = c.refer("0x04 -> 0x00 tile", bid, tb, &[0x00]) {
                let n = u16at(d, 10);
                if tm.desc[4].1 == n {
                    c.f.ok("0x04 holds one record per segment of its tile");
                } else {
                    c.f.fail("0x04 holds one record per segment of its tile", format!("block {bid:#x}: {n} records, tile {tb:#x} has {} segments", tm.desc[4].1));
                }
            }
        }
        0x06 => {
            let (o, n) = m.desc[0];
            let rec = c.rec(0x32);
            for i in 0..n {
                let r = o + rec * i;
                let (pb, po, pid) = (u32at(d, r), u16at(d, r + 4), u32at(d, r + 0x10));
                if pb == 0 {
                    // a POI that is only drawn (category 28 on the 2019 disc): no 0x10 block, no offset, no POI_ID
                    if po == 0 && pid == 0 {
                        c.f.ok("0x06 POI without detail has no offset and no POI_ID");
                    } else {
                        c.f.fail("0x06 POI without detail has no offset and no POI_ID", format!("block {bid:#x} record {i}: no 0x10 block but offset {po}, POI_ID {pid:#x}"));
                    }
                } else {
                    c.at("0x06 POI -> index record of its 0x10 block", bid, pb, &[0x10], 0, 8, 0, po, 0);
                }
                c.string("0x06 POI brand", bid, d, u16at(d, r + 0x0C), t0, true);
            }
        }
        0x10 => {
            let (o0, n0) = m.desc[0];
            let (o1, n1) = m.desc[1];
            let (o4, n4) = m.desc[4];
            let r1 = c.rec(0x2f);
            for i in 0..n0 {
                let r = o0 + 8 * i;
                c.string("0x10 S0 name", bid, d, u16at(d, r), t0, true);
                c.string("0x10 S0 locality", bid, d, u16at(d, r + 4), t0, true);
                c.own("0x10 S0 -> S1 detail", bid, m, 1, r1, 0, u16at(d, r + 6), 0, false);
            }
            for i in 0..n1 {
                let r = o1 + r1 * i;
                c.own("0x10 S1 -> S4 road link", bid, m, 4, 8, 0, u16at(d, r + 8), 0, true);
                for f in [0x0C, 0x0E, 0x10, 0x12, 0x14, 0x1A, 0x20, 0x22] {
                    c.string("0x10 S1 text field", bid, d, u16at(d, r + f), t0, true);
                }
            }
            let s4 = c.s4rec(0x00);
            for i in 0..n4 {
                let r = o4 + 8 * i;
                let b = u32at(d, r);
                if b != 0 {
                    c.at("0x10 S4 road link -> segment of a 0x00 tile", bid, b, &[0x00], 4, s4, 0, u16at(d, r + 4), 0);
                }
            }
        }
        0x08 => {
            let (o, n) = m.desc[0];
            for i in 0..n {
                let b = u32at(d, o + 4 * i);
                if b != 0 {
                    c.refer("0x08 grid entry -> 0x09 cell", bid, b, &[0x09]);
                }
            }
        }
        0x09 => {
            let (o1, n1) = m.desc[1];
            let (o0, n0) = m.desc[0];
            for i in 0..n0 {
                c.own("0x09 item -> S1 tile entry", bid, m, 1, 4, 0, u16at(d, o0 + 2 * i), 0, true);
            }
            for i in 0..n1 {
                c.refer("0x09 S1 -> tile", bid, u32at(d, o1 + 4 * i), &TILES);
            }
        }
        0x18 => {
            let (o, n) = m.desc[0];
            for i in 0..n {
                let b = u32at(d, o + 8 * i);
                if b != 0 {
                    if let Some(tm) = c.refer("0x18 S0 -> 0x17 block", bid, b, &[0x17]) {
                        let _ = tm;
                    }
                }
            }
        }
        0x1A => {
            let (o, n) = m.desc[0];
            for i in 0..n {
                c.refer("0x1A S0 -> 0x19 block", bid, u32at(d, o + 8 * i), &[0x19]);
            }
            let b = u32at(d, o + 8 * n);
            if b != 0 {
                c.refer("0x1A terminator", bid, b, &[0x19]);
            }
        }
        0x1B => {
            c.refer("0x1B root -> 0x1A", bid, u32at(d, 0x0C), &[0x1A]);
        }
        0x17 | 0x19 => {
            if t == 0x17 {
                // location records: two links to the segment of a 0x00 tile at +0x28 / +0x2C with the offsets at +0x30 / +0x32
                let (o, n) = m.desc[0];
                let (rs, s4) = (c.rec(0x46), c.s4rec(0x00));
                for i in 0..n {
                    let r = o + rs * i;
                    if rs >= 0x34 {
                        for (f, of) in [(0x28usize, 0x30usize), (0x2C, 0x32)] {
                            let tb = u32at(d, r + f);
                            if tb != 0 {
                                c.at("0x17 location -> segment of a 0x00 tile", bid, tb, &[0x00], 4, s4, 0, u16at(d, r + of), 0);
                            }
                        }
                    }
                }
            }
            for (f, what) in [(0x0Cusize, "next block of the chain"), (0x10, "previous block of the chain")] {
                let b = u32at(d, f);
                if b != 0 {
                    c.refer(if what.starts_with('n') { "0x17/0x19 chain next" } else { "0x17/0x19 chain previous" }, bid, b, &[t]);
                }
            }
            if t == 0x19 {
                let (o, n) = m.desc[0];
                let s4 = c.s4rec(0x00);
                for i in 0..n {
                    let r = o + 40 * i;
                    let tb = u32at(d, r + 4);
                    if tb != 0 {
                        c.at("0x19 record -> segment of its 0x00 tile", bid, tb, &[0x00], 4, s4, 0, u16at(d, r + 0x14), 0);
                    }
                    for f in [0x08usize, 0x0C] {
                        let lb = u32at(d, r + f);
                        if lb != 0 {
                            let off = u16at(d, if f == 0x08 { r + 0x16 } else { r + 0x18 });
                            c.at("0x19 link -> record of a 0x19 block", bid, lb, &[0x19], 0, 40, 0, off, 0);
                        }
                    }
                }
            }
        }
        0x00..=0x03 => tile(c, bid, t, m, d),
        _ => {}
    }
}

fn tile(c: &mut Ctx, bid: u32, t: u16, m: &Meta, d: &[u8]) {
    if t == 0x00 {
        for (name, _, msg) in oracle00::check(d, c.table, None, false) {
            c.f.fail(match name {
                "desc" => "road tile in-block: descriptor sections",
                "contig" => "road tile in-block: sections contiguous",
                "s4_node" => "road tile in-block: S4 node pointers",
                "s4_shape" => "road tile in-block: S4 shape pointers",
                "s4_ptr" => "road tile in-block: S4 ranges into S10/S11/S12/S13",
                "s4_next" => "road tile in-block: S4 next-segment pointers",
                "s4_name" => "road tile in-block: S4 name pointer",
                "s56_s4" => "road tile in-block: S5/S6 first segment",
                "names" => "road tile in-block: name strings",
                _ => "road tile in-block: other",
            }, format!("block {bid:#x}: {msg}"));
        }
        c.f.ok("road tile in-block structure (oracle)");
    }
    if d.len() >= 4 {
        if be32(d, 0) == bid {
            c.f.ok("road tile holds its own BLOCK_ID at +0");
        } else {
            c.f.fail("road tile holds its own BLOCK_ID at +0", format!("block {bid:#x}: +0 holds {:#x}", be32(d, 0)));
        }
    }
    // +0x54: the 0x04 block of this tile, which must name the tile back
    if t == 0x00 {
        let h = u32at(d, 0x54);
        let want = c.home04.get(&bid).copied().unwrap_or(0);
        if h == want {
            c.f.ok("road tile +0x54 = the 0x04 block that names it");
            if h != 0 {
                c.edges.push(((c.f.cur as u64) << 32) | (h >> 8) as u64);
                c.seen.push(h);
            }
        } else {
            c.f.fail("road tile +0x54 = the 0x04 block that names it", format!("block {bid:#x}: +0x54 holds {h:#x}, the 0x04 block naming it is {want:#x}"));
        }
    }
    if t != 0 {
        coarse(c, bid, t, m, d);
    }
    let parent = u32at(d, 0x58);
    if parent != 0 {
        c.refer("road tile parent (+0x58) -> coarse tile", bid, parent, &[0x01, 0x02, 0x03]);
    }
    let (o, n) = m.desc[6];
    let rec = c.rec(0x06);
    for i in 0..n {
        let r = o + rec * i;
        let (nb, off) = (u32at(d, r + 8), u16at(d, r + 12));
        if nb == 0 {
            continue;
        }
        c.at("S6 edge node twin -> S6 record of the neighbour tile", bid, nb, &[t], 6, rec, 0, off, 0);
        // the twin must point back at this node
        // a node shared by two tiles points at its twin and back; at a corner three or four tiles share it and the
        // pointers form a cycle: following them must come back to this node
        let step = |at: (u32, usize)| c.twins.get(&at.0).and_then(|v| v.binary_search_by(|x| x.0.cmp(&at.1)).ok().map(|k| (v[k].1, v[k].2)));
        let mut cur = (nb, off);
        let mut ok = false;
        for _ in 0..8 {
            match step(cur) {
                Some(nx) if nx == (bid, r) => {
                    ok = true;
                    break;
                }
                Some(nx) => cur = nx,
                None => break,
            }
        }
        if ok {
            c.f.ok("S6 twin pointers return to this node");
        } else {
            c.f.fail("S6 twin pointers return to this node", format!("block {bid:#x} S6 +{r} -> {nb:#x} +{off}: no way back within 8 steps"));
        }
    }
    if t != 0 {
        let (o, n) = m.desc[8];
        for i in 0..n {
            let b = u32at(d, o + 4 * i);
            if b != 0 {
                let down = if t == 3 { 0 } else { t + 1 };
                c.refer("S8 level grid -> tile one level down", bid, b, &[down]);
            }
        }
    }
    let (o, n) = m.desc[9];
    for i in 0..n {
        let b = u32at(d, o + 8 * i);
        if b != 0 {
            c.refer("S9 neighbour -> tile", bid, b, &ROAD);
        }
    }
    for (sec, key, what) in [(10usize, 0x14u16, "S10 forbidden turn -> segment"), (13, 0x4C, "S13 mark -> segment")] {
        let (o, n) = m.desc[sec];
        let r = c.rec(key);
        for i in 0..n {
            let (b, off) = (u32at(d, o + r * i), u16at(d, o + r * i + 4));
            let s4 = c.s4rec(t);
            c.at(what, bid, b, &[t], 4, s4, 0, off, 0);
        }
    }
}

/// In-block pointers of a coarse road tile (0x01-0x03), the checks of `oracle00` for a segment record of T[0x09] bytes:
/// nodes in S5/S6, shape in S7, next segments in S4, the ranges into S10, S12, S13, and the first segment of every node.
fn coarse(c: &mut Ctx, bid: u32, t: u16, m: &Meta, d: &[u8]) {
    let s4r = c.s4rec(t);
    // (section, record size, extra records the descriptor does not count)
    let sec = |i: usize, r: usize, x: usize| (m.desc[i].0, m.desc[i].1 + x, r);
    let has = |s: (usize, usize, usize), v: usize, end: bool| s.1 + (end as usize) > 0 && v >= s.0 && (v - s.0) % s.2 == 0 && (v - s.0) / s.2 < s.1 + end as usize;
    let (s4, s5, s6, s7) = (sec(4, s4r, 1), sec(5, 8, 0), sec(6, 16, 0), sec(7, 6, 0));
    if m.desc[4].1 == 0 {
        return;
    }
    let mut bad = |c: &mut Ctx, what: &'static str, ok: bool, msg: String| {
        if ok {
            c.f.ok(what);
        } else {
            c.f.fail(what, msg);
        }
    };
    let n = m.desc[4].1;
    let mut prev = [0usize; 3];
    for k in 0..n {
        let r = s4.0 + s4r * k;
        for f in [0usize, 2] {
            let v = u16at(d, r + f);
            bad(c, "coarse tile in-block: S4 node pointers", has(s5, v, false) || has(s6, v, false), format!("block {bid:#x} S4[{k}] +{f} = {v}"));
        }
        let v = u16at(d, r + 4);
        bad(c, "coarse tile in-block: S4 shape pointer", has(s7, v, true), format!("block {bid:#x} S4[{k}] +4 = {v}"));
        for f in [6usize, 8] {
            let v = u16at(d, r + f);
            bad(c, "coarse tile in-block: S4 next-segment pointers", v == 0 || has(s4, v, false), format!("block {bid:#x} S4[{k}] +{f} = {v}"));
        }
        for (j, (f, si, rr)) in [(0x12usize, 10usize, 8usize), (0x14, 12, 6), (0x16, 13, 8)].into_iter().enumerate() {
            let v = u16at(d, r + f);
            let ok = has(sec(si, rr, 0), v, true) && v >= prev[j];
            prev[j] = v;
            bad(c, "coarse tile in-block: S4 ranges into S10/S12/S13", ok, format!("block {bid:#x} S4[{k}] +{f:#x} = {v}"));
        }
    }
    for (si, s) in [(5usize, s5), (6, s6)] {
        for k in 0..s.1 {
            let v = u16at(d, s.0 + s.2 * k + 4);
            bad(c, "coarse tile in-block: S5/S6 first segment", has(s4, v, false), format!("block {bid:#x} S{si}[{k}] +4 = {v}"));
        }
    }
}
