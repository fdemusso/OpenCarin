//! Editable model of a decoded type 0x00 street tile (DB-REL >= 27): port of
//! `carin/parser/cf1/tile00.py` (`parse`, `build`, `check`, `normalize`, `graph`, `polyline`).
//!
//! Python object identity becomes indices: a node is an index into the `nodes` arena (S5 and S6
//! order live in `order5` / `order6`), a segment is its index in `segs`. Every Python `TileError`
//! is an `Err(TileError)`; the reads that raise `struct.error` / `IndexError` there panic here, so
//! callers use `quietly` the way the Python callers use `except Exception`.
use crate::disc::{be16, be32};
use crate::tmcgeom::tile_frame_full;
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub const SECTOR: usize = 512;
const ORDER: [usize; 15] = [0, 1, 2, 3, 4, 5, 6, 7, 9, 8, 10, 11, 12, 13, 14];
const S8_REC: usize = 4;
const K: f64 = 2_000_000_000.0 / 360.0;
const LON_ORIGIN: f64 = -30.0;
const LAT_ORIGIN: f64 = 0.0;
const VERTEX_SHIFT: u32 = 6;
const SEG_PTR: [usize; 8] = [0x00, 0x02, 0x04, 0x06, 0x08, 0x12, 0x14, 0x16];

// RECORD_SIZE_TABLE indices (constants.py)
const T_DESC_BASE: u16 = 0x05;
const T_REC_S6: u16 = 0x06;
const T_REC_S4: u16 = 0x08;
const T_TAIL_S4: u16 = 0x09;
const T_PROLOG: u16 = 0x0B;
const T_REC_S7: u16 = 0x0C;
const T_REC_S9: u16 = 0x0F;
const T_REC_S5: u16 = 0x10;
const T_REC_S3: u16 = 0x12;
const T_REC_S11: u16 = 0x13;
const T_REC_S10: u16 = 0x14;
const T_REC_S12: u16 = 0x15;
const T_REC_S0: u16 = 0x40;
const T_REC_S13: u16 = 0x4C;
const T_REC_S14: u16 = 0x59;

#[derive(Debug, Clone, PartialEq)]
pub struct TileError(pub String);

type R<T> = Result<T, TileError>;

fn err<T>(msg: String) -> R<T> {
    Err(TileError(msg))
}

fn tt(table: &HashMap<u16, u16>, k: u16) -> usize {
    *table.get(&k).unwrap_or_else(|| panic!("RECORD_SIZE_TABLE lacks entry {k:#x}")) as usize
}

/// `struct.unpack_from(">H", d, o)`: raises (panics) past the end.
fn u16at(d: &[u8], o: usize) -> usize {
    assert!(o + 2 <= d.len(), "read at {o} outside the block ({} bytes)", d.len());
    be16(d, o) as usize
}

fn u32at(d: &[u8], o: usize) -> u32 {
    assert!(o + 4 <= d.len(), "read at {o} outside the block ({} bytes)", d.len());
    be32(d, o)
}

/// Python slice `d[a:b]`: never raises, clamps.
fn sl(d: &[u8], a: usize, b: usize) -> &[u8] {
    let a = a.min(d.len());
    let b = b.min(d.len()).max(a);
    &d[a..b]
}

/// `text_end` of decoder_00.py: last byte of the name blob (start - 1 for an empty one).
pub fn text_end(d: &[u8], start: usize) -> i64 {
    let last = d.iter().rposition(|&b| b != 0).map_or(-1, |p| p as i64);
    if last < start as i64 {
        return start as i64 - 1;
    }
    (last + 1).min(d.len() as i64 - 1)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub sec: u8,
    pub u: usize,
    pub v: usize,
    pub flags: usize,
    /// first segment of its cycle (index into `segs`)
    pub first: Option<usize>,
    pub ext: Option<(u32, usize, usize)>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Tgt {
    Seg(usize),
    Ext(usize),
}

#[derive(Clone, Debug)]
pub struct Seg {
    pub raw: Vec<u8>,
    /// node arena indices
    pub a: usize,
    pub b: usize,
    pub nxt_a: Option<usize>,
    pub nxt_b: Option<usize>,
    pub shape: Vec<Vec<u8>>,
    pub turns: Vec<(u32, Tgt, usize)>,
    pub tmc: Vec<Vec<u8>>,
    pub tolls: Vec<(u32, Tgt, usize)>,
    /// (text rel, text rel, flags)
    pub signs: Vec<(Option<usize>, Option<usize>, usize)>,
    pub name: usize,
}

/// A field of a passive section record: a plain value, a text pointer or a pointer into another
/// section (`("t", rel)` / `("S", sec, idx)` in Python).
#[derive(Clone, Debug, PartialEq)]
pub enum PF {
    Int(usize),
    T(usize),
    S(usize, usize),
}

#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub x0: i64,
    pub y0: i64,
    pub width: i64,
    pub height: i64,
}

pub struct Tile00 {
    pub table: HashMap<u16, u16>,
    pub prolog: Vec<u8>,
    pub tile_id: u32,
    pub segs: Vec<Seg>,
    pub s4_sentinel: Vec<u8>,
    pub nodes: Vec<Node>,
    pub order5: Vec<usize>,
    pub order6: Vec<usize>,
    pub groups: Vec<[usize; 2]>,
    pub passive: BTreeMap<usize, Vec<Vec<PF>>>,
    pub raw_sections: BTreeMap<usize, Vec<Vec<u8>>>,
    pub gaps: BTreeMap<usize, Vec<u8>>,
    pub blob: Vec<u8>,
    pub extra_sectors: i64,
    pub zero_empty: BTreeSet<usize>,
    pub frame: Option<Frame>,
    rec: [usize; 15],
}

/// Layout-independent description of a tile (`Tile00.graph`): equal for two tiles that differ only
/// in where their sections sit.
#[derive(Clone, Debug, PartialEq)]
pub struct SegG {
    raw: Vec<u8>,
    a: (u8, usize),
    b: (u8, usize),
    next_a: Option<usize>,
    next_b: Option<usize>,
    shape: Vec<Vec<u8>>,
    turns: Vec<(u32, GT, usize)>,
    tolls: Vec<(u32, GT, usize)>,
    tmc: Vec<Vec<u8>>,
    signs: Vec<(Option<Vec<u8>>, Option<Vec<u8>>, usize)>,
    name: usize,
}

#[derive(Clone, Debug, PartialEq)]
enum GT {
    Seg(usize),
    Ext(usize),
}

#[derive(Clone, Debug, PartialEq)]
enum PG {
    Int(usize),
    Text(Vec<u8>),
    S(usize, usize),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Graph {
    tile_id: u32,
    header: Vec<u8>,
    segments: Vec<SegG>,
    nodes5: Vec<(usize, usize, usize, Option<usize>)>,
    nodes6: Vec<(usize, usize, usize, Option<usize>, Option<(u32, usize, usize)>)>,
    groups: Vec<[usize; 2]>,
    passive: BTreeMap<usize, Vec<Vec<PG>>>,
    raw: BTreeMap<usize, Vec<Vec<u8>>>,
    pub gaps: BTreeMap<usize, Vec<u8>>,
    blob: Vec<u8>,
    extra_sectors: i64,
}

impl Graph {
    /// Names of the top-level parts (and segment indices) where two graphs differ (`diff_graph`).
    pub fn diff(&self, b: &Graph) -> Vec<String> {
        let mut out = Vec::new();
        let mut part = |name: &str, differs: bool| {
            if differs {
                out.push(name.to_string());
            }
        };
        part("tile_id", self.tile_id != b.tile_id);
        part("header", self.header != b.header);
        // `segments` is expanded (count, then each differing index) instead of one name
        let mut segs = Vec::new();
        if self.segments.len() != b.segments.len() {
            segs.push(format!("segments: {} vs {}", self.segments.len(), b.segments.len()));
        }
        for (i, (x, y)) in self.segments.iter().zip(&b.segments).enumerate() {
            if x != y {
                segs.push(format!("segment {i}"));
            }
        }
        let mut tail = Vec::new();
        let mut part2 = |name: &str, differs: bool| {
            if differs {
                tail.push(name.to_string());
            }
        };
        part2("nodes5", self.nodes5 != b.nodes5);
        part2("nodes6", self.nodes6 != b.nodes6);
        part2("groups", self.groups != b.groups);
        part2("passive", self.passive != b.passive);
        part2("raw", self.raw != b.raw);
        part2("gaps", self.gaps != b.gaps);
        part2("blob", self.blob != b.blob);
        part2("extra_sectors", self.extra_sectors != b.extra_sectors);
        out.extend(segs);
        out.extend(tail);
        out
    }
}

fn floor_divmod(a: i64, b: i64) -> (i64, i64) {
    (a.div_euclid(b), a.rem_euclid(b))
}

impl Tile00 {
    // ------------------------------------------------------------------ parse
    pub fn parse(d: &[u8], table: &HashMap<u16, u16>) -> R<Tile00> {
        let rec4 = tt(table, T_REC_S4);
        let tail = tt(table, T_TAIL_S4);
        if rec4 != 32 || tail != 26 {
            return err(format!("only the DB-REL >= 27 record layout is modelled (rec {rec4}, tail {tail})"));
        }
        let base = tt(table, T_DESC_BASE);
        let ent: Vec<(usize, usize)> = (0..15).map(|i| (u16at(d, base + 4 * i), u16at(d, base + 4 * i + 2))).collect();
        if (1..=3).contains(&u16at(d, 4)) {
            return err("coarse tile (BLOCK_TYPE 0x01-0x03): not ported".to_string());
        }
        let mut rec = [0usize; 15];
        for (s, r) in [
            (0, T_REC_S0), (1, T_REC_S0), (2, T_REC_S0), (3, T_REC_S3), (5, T_REC_S5), (6, T_REC_S6), (7, T_REC_S7),
            (9, T_REC_S9), (10, T_REC_S10), (11, T_REC_S11), (12, T_REC_S12), (13, T_REC_S13), (14, T_REC_S14),
        ] {
            rec[s] = tt(table, r);
        }
        rec[4] = rec4;
        rec[8] = S8_REC;
        let extra = |s: usize| (s == 3 || s == 4) as usize;
        let tile_id = u32at(d, 0);
        let prolog = sl(d, 0, tt(table, T_PROLOG)).to_vec();
        let mut start = [0usize; 15];
        let mut count = [0usize; 15];
        for s in ORDER {
            start[s] = ent[s].0;
            count[s] = ent[s].1;
        }
        let mut pos = tt(table, T_PROLOG);
        let mut zero_empty = BTreeSet::new();
        let mut gaps = BTreeMap::new();
        for (oi, &s) in ORDER.iter().enumerate() {
            if count[s] == 0 && start[s] == 0 && pos != 0 {
                zero_empty.insert(s);
                start[s] = pos;
            }
            if start[s] != pos {
                return err(format!("S{s} starts at {}, expected {pos} (gap {})", start[s], start[s] as i64 - pos as i64));
            }
            let end = pos + (count[s] + extra(s)) * rec[s];
            if oi + 1 < ORDER.len() {
                let nxt = ORDER[oi + 1];
                let nstart = if count[nxt] == 0 && ent[nxt].0 == 0 { end } else { ent[nxt].0 };
                let gap = nstart as i64 - end as i64;
                if gap < 0 {
                    return err(format!("S{s} overlaps S{nxt}"));
                }
                gaps.insert(s, sl(d, end, end + gap as usize).to_vec());
                pos = end + gap as usize;
            } else {
                pos = end;
            }
        }
        let text_start = pos;
        let blob = if text_start < d.len() {
            let e = text_end(d, text_start);
            sl(d, text_start, (e + 1) as usize).to_vec()
        } else {
            Vec::new()
        };
        let used = text_start + blob.len();
        let extra_sectors = floor_divmod(d.len() as i64 - used.div_ceil(SECTOR) as i64 * SECTOR as i64, SECTOR as i64).0;
        if extra_sectors < 0 || sl(d, used, d.len()).iter().any(|&b| b != 0) {
            return err("data after the name blob".to_string());
        }

        let idx_of = |v: usize, sec: usize, what: &str, allow_null: bool| -> R<Option<usize>> {
            if v == 0 && allow_null {
                return Ok(None);
            }
            let (i, m) = floor_divmod(v as i64 - start[sec] as i64, rec[sec] as i64);
            if m != 0 || !(0 <= i && i <= count[sec] as i64) {
                return err(format!("{what}: {v} is not a record boundary of S{sec}"));
            }
            Ok(Some(i as usize))
        };
        let text_rel = |v: usize, what: &str| -> R<Option<usize>> {
            if v == 0 {
                return Ok(None);
            }
            if !(text_start <= v && v <= text_start + blob.len()) {
                return err(format!("{what}: {v} is outside the name blob"));
            }
            Ok(Some(v - text_start))
        };

        // nodes (S5, S6)
        let mut nodes: Vec<Node> = Vec::new();
        let mut first_raw: Vec<usize> = Vec::new();
        let mut by_off: HashMap<usize, usize> = HashMap::new();
        let (mut order5, mut order6) = (Vec::new(), Vec::new());
        for sec in [5usize, 6] {
            for i in 0..count[sec] {
                let o = start[sec] + rec[sec] * i;
                let (u, v, first, flags) = (u16at(d, o), u16at(d, o + 2), u16at(d, o + 4), u16at(d, o + 6));
                let ext = if sec == 6 { Some((u32at(d, o + 8), u16at(d, o + 12), u16at(d, o + 14))) } else { None };
                if sec == 6 && rec[6] != 16 {
                    return err("S6 record is not 16 B".to_string());
                }
                let id = nodes.len();
                nodes.push(Node { sec: sec as u8, u, v, flags, first: None, ext });
                first_raw.push(first);
                by_off.insert(o, id);
                if sec == 5 { order5.push(id) } else { order6.push(id) }
            }
        }

        // segments
        let s4 = start[4];
        let n4 = count[4];
        let mut segs: Vec<Seg> = (0..n4)
            .map(|i| {
                let mut raw = sl(d, s4 + rec4 * i, s4 + rec4 * (i + 1)).to_vec();
                assert!(raw.len() == rec4, "truncated segment record {i}");
                for o in SEG_PTR.iter().copied().chain([tail, tail + 4]) {
                    raw[o] = 0;
                    raw[o + 1] = 0;
                }
                Seg { raw, a: 0, b: 0, nxt_a: None, nxt_b: None, shape: vec![], turns: vec![], tmc: vec![], tolls: vec![], signs: vec![], name: 0 }
            })
            .collect();
        let seg_by_off: HashMap<usize, usize> = (0..n4).map(|i| (s4 + rec4 * i, i)).collect();
        let s4_sentinel = sl(d, s4 + rec4 * n4, s4 + rec4 * (n4 + 1)).to_vec();
        let seg_ref = |v: usize, what: &str| -> R<Option<usize>> {
            if v == 0 {
                return Ok(None);
            }
            match seg_by_off.get(&v) {
                Some(&i) => Ok(Some(i)),
                None => err(format!("{what}: {v} is not a segment")),
            }
        };
        for (id, nd) in nodes.iter_mut().enumerate() {
            nd.first = seg_ref(first_raw[id], "node first")?;
        }
        for (i, sg) in segs.iter_mut().enumerate() {
            let o = s4 + rec4 * i;
            for f in [0x00usize, 0x02] {
                let v = u16at(d, o + f);
                let Some(&nid) = by_off.get(&v) else { return err(format!("S4[{i}] +{f:#x}: {v} is not a node")) };
                if f == 0 { sg.a = nid } else { sg.b = nid }
            }
            sg.nxt_a = seg_ref(u16at(d, o + 0x06), "next start")?;
            sg.nxt_b = seg_ref(u16at(d, o + 0x08), "next end")?;
            sg.name = idx_of(u16at(d, o + tail), 2, "street record", false)?.unwrap();
        }
        // ranges owned by each segment: S7, S10, S11, S12, S13
        let fields = [(0x04usize, 7usize), (0x12, 10), (0x14, 12), (0x16, 13), (tail + 4, 11)];
        for (f, sec) in fields {
            let mut ptrs: Vec<usize> = (0..n4).map(|i| u16at(d, s4 + rec4 * i + f)).collect();
            ptrs.push(u16at(d, s4 + rec4 * n4 + f));
            let end_sec = start[sec] + count[sec] * rec[sec];
            if ptrs[ptrs.len() - 1] != end_sec || ptrs.windows(2).any(|w| w[0] > w[1]) || (n4 > 0 && ptrs[0] != start[sec]) {
                return err(format!("S4 +{f:#x} -> S{sec} is not a monotone cover of the section"));
            }
            for (i, sg) in segs.iter_mut().enumerate() {
                let mut ents: Vec<Vec<u8>> = Vec::new();
                let mut p = ptrs[i];
                while p < ptrs[i + 1] {
                    ents.push(sl(d, p, p + rec[sec]).to_vec());
                    p += rec[sec];
                }
                if (ptrs[i + 1] - ptrs[i]) % rec[sec] != 0 {
                    return err(format!("S4[{i}] range in S{sec} is not whole records"));
                }
                match sec {
                    7 => sg.shape = ents,
                    12 => sg.tmc = ents,
                    10 | 13 => {
                        let mut lst = Vec::new();
                        for e in &ents {
                            assert!(e.len() == 8, "struct.unpack(\">IHH\") needs 8 bytes, got {}", e.len());
                            let (tid, off, fl) = (be32(e, 0), be16(e, 4) as usize, be16(e, 6) as usize);
                            let tgt = if tid == tile_id && seg_by_off.contains_key(&off) {
                                Tgt::Seg(seg_by_off[&off])
                            } else if tid != tile_id {
                                Tgt::Ext(off)
                            } else {
                                return err(format!("S4[{i}] -> S{sec}: own-tile entry {off} is not a segment"));
                            };
                            lst.push((tid, tgt, fl));
                        }
                        if sec == 10 { sg.turns.extend(lst) } else { sg.tolls.extend(lst) }
                    }
                    _ => {
                        for e in &ents {
                            assert!(e.len() == 6, "struct.unpack(\">HHH\") needs 6 bytes, got {}", e.len());
                            let (p0, p2, fl) = (be16(e, 0) as usize, be16(e, 2) as usize, be16(e, 4) as usize);
                            sg.signs.push((text_rel(p0, "S11 +0")?, text_rel(p2, "S11 +2")?, fl));
                        }
                    }
                }
            }
        }

        // S3 level groups
        let s3 = start[3];
        let firsts: Vec<(usize, usize)> = (0..=count[3]).map(|k| (u16at(d, s3 + 4 * k), u16at(d, s3 + 4 * k + 2))).collect();
        let sg4: Vec<usize> = firsts.iter().map(|&(a, _)| idx_of(a, 4, "S3 segment", false).map(|x| x.unwrap())).collect::<R<_>>()?;
        let sg5: Vec<usize> = firsts.iter().map(|&(_, b)| idx_of(b, 5, "S3 node", false).map(|x| x.unwrap())).collect::<R<_>>()?;
        if sg4[0] != 0
            || sg5[0] != 0
            || sg4[sg4.len() - 1] != n4
            || sg5[sg5.len() - 1] != count[5]
            || sg4.windows(2).any(|w| w[0] > w[1])
            || sg5.windows(2).any(|w| w[0] > w[1])
        {
            return err("S3 groups do not tile S4 and S5".to_string());
        }
        let groups: Vec<[usize; 2]> = (0..count[3]).map(|k| [sg4[k + 1] - sg4[k], sg5[k + 1] - sg5[k]]).collect();

        // passive sections
        let spec: [(usize, Vec<(usize, Option<usize>)>); 4] = [
            (0, vec![(0, None), (4, Some(14))]),
            (1, vec![(0, None), (2, None), (4, Some(0)), (6, Some(14)), (8, Some(14))]),
            (2, vec![(0, None), (2, None), (4, Some(1)), (6, Some(14))]),
            (14, vec![(0, None)]),
        ];
        let mut passive = BTreeMap::new();
        for (s, fs) in &spec {
            let s = *s;
            let mut recs = Vec::new();
            for i in 0..count[s] {
                let o = start[s] + rec[s] * i;
                let mut f: Vec<usize> = if s == 14 {
                    assert!(o + 4 <= d.len(), "S14 record outside the block");
                    vec![u16at(d, o), d[o + 2] as usize, d[o + 3] as usize]
                } else {
                    (0..5).map(|k| u16at(d, o + 2 * k)).collect()
                };
                let mut out: Vec<PF> = f.drain(..).map(PF::Int).collect();
                for &(fo, tgt) in fs {
                    let k = if s != 14 { fo / 2 } else { 0 };
                    let v = match &out[k] { PF::Int(v) => *v, _ => unreachable!() };
                    let what = format!("S{s}[{i}] +{fo}");
                    out[k] = match tgt {
                        None if v != 0 => PF::T(text_rel(v, &what)?.unwrap()),
                        Some(t) if v != 0 => PF::S(t, idx_of(v, t, &what, true)?.unwrap()),
                        _ => PF::Int(0),
                    };
                }
                recs.push(out);
            }
            passive.insert(s, recs);
        }
        let mut raw_sections = BTreeMap::new();
        for s in [8usize, 9] {
            raw_sections.insert(s, (0..count[s]).map(|i| sl(d, start[s] + rec[s] * i, start[s] + rec[s] * (i + 1)).to_vec()).collect());
        }
        let frame = tile_frame_full(d, table).map(|(x0, y0, width, height)| Frame { x0, y0, width, height });
        Ok(Tile00 {
            table: table.clone(), prolog, tile_id, segs, s4_sentinel, nodes, order5, order6, groups, passive, raw_sections,
            gaps, blob, extra_sectors, zero_empty, frame, rec,
        })
    }

    // ------------------------------------------------------------------ build
    /// (section counts, section start offsets, name blob start) of the tile as it would be built.
    pub(crate) fn layout(&self) -> ([usize; 15], [usize; 15], usize) {
        let segs = &self.segs;
        let mut count = [0usize; 15];
        count[0] = self.passive[&0].len();
        count[1] = self.passive[&1].len();
        count[2] = self.passive[&2].len();
        count[3] = self.groups.len();
        count[4] = segs.len();
        count[5] = self.order5.len();
        count[6] = self.order6.len();
        count[7] = segs.iter().map(|s| s.shape.len()).sum();
        count[8] = self.raw_sections[&8].len();
        count[9] = self.raw_sections[&9].len();
        count[10] = segs.iter().map(|s| s.turns.len()).sum();
        count[11] = segs.iter().map(|s| s.signs.len()).sum();
        count[12] = segs.iter().map(|s| s.tmc.len()).sum();
        count[13] = segs.iter().map(|s| s.tolls.len()).sum();
        count[14] = self.passive[&14].len();
        let mut start = [0usize; 15];
        let mut pos = tt(&self.table, T_PROLOG);
        for s in ORDER {
            start[s] = pos;
            pos += (count[s] + (s == 3 || s == 4) as usize) * self.rec[s] + self.gaps.get(&s).map_or(0, |g| g.len());
        }
        (count, start, pos)
    }

    pub fn build(&self) -> Vec<u8> {
        let rec = self.rec;
        let rec4 = rec[4];
        let tail = 26usize;
        let segs = &self.segs;
        let n4 = segs.len();
        let (count, start, text_start) = self.layout();
        let fields = [(0x04usize, 7usize), (0x12, 10), (0x14, 12), (0x16, 13), (tail + 4, 11)];
        let total = text_start + self.blob.len();
        let size = (total.div_ceil(SECTOR) as i64 + self.extra_sectors) as usize * SECTOR;
        let mut out = vec![0u8; size];
        out[..self.prolog.len()].copy_from_slice(&self.prolog);
        let base = tt(&self.table, T_DESC_BASE);
        let put16 = |out: &mut Vec<u8>, o: usize, v: usize| {
            assert!(v <= 0xFFFF, "struct.pack(\">H\") overflow: {v}");
            out[o..o + 2].copy_from_slice(&(v as u16).to_be_bytes());
        };
        for s in 0..15 {
            let st = if self.zero_empty.contains(&s) && count[s] == 0 { 0 } else { start[s] };
            put16(&mut out, base + 4 * s, st);
            put16(&mut out, base + 4 * s + 2, count[s]);
        }
        let mut node_off: HashMap<usize, usize> = HashMap::new();
        for (sec, lst) in [(5usize, &self.order5), (6, &self.order6)] {
            for (i, &id) in lst.iter().enumerate() {
                node_off.insert(id, start[sec] + rec[sec] * i);
            }
        }
        let seg_off = |i: usize| start[4] + rec4 * i;
        let seg_ptr = |s: Option<usize>| s.map_or(0, seg_off);
        let text_abs = |v: Option<usize>| v.map_or(0, |v| text_start + v);
        for (sec, lst) in [(5usize, &self.order5), (6, &self.order6)] {
            for &id in lst {
                let nd = &self.nodes[id];
                let o = node_off[&id];
                put16(&mut out, o, nd.u);
                put16(&mut out, o + 2, nd.v);
                put16(&mut out, o + 4, seg_ptr(nd.first));
                put16(&mut out, o + 6, nd.flags);
                if sec == 6 {
                    let (a, b, c) = nd.ext.expect("S6 node without ext");
                    out[o + 8..o + 12].copy_from_slice(&a.to_be_bytes());
                    put16(&mut out, o + 12, b);
                    put16(&mut out, o + 14, c);
                }
            }
        }
        let mut cur: HashMap<usize, usize> = [7, 10, 11, 12, 13].iter().map(|&s| (s, start[s])).collect();
        for (i, sg) in segs.iter().enumerate() {
            let o = start[4] + rec4 * i;
            out[o..o + rec4].copy_from_slice(&sg.raw);
            put16(&mut out, o, node_off[&sg.a]);
            put16(&mut out, o + 2, node_off[&sg.b]);
            put16(&mut out, o + 6, seg_ptr(sg.nxt_a));
            put16(&mut out, o + 8, seg_ptr(sg.nxt_b));
            put16(&mut out, o + tail, start[2] + rec[2] * sg.name);
            for (f, sec) in fields {
                put16(&mut out, o + f, cur[&sec]);
            }
            for e in &sg.shape {
                assert!(e.len() == 6, "S7 record is not 6 B");
                let c = cur[&7];
                out[c..c + 6].copy_from_slice(e);
                *cur.get_mut(&7).unwrap() += 6;
            }
            for (lst, sec) in [(&sg.turns, 10usize), (&sg.tolls, 13)] {
                for (tid, tgt, fl) in lst {
                    let c = cur[&sec];
                    out[c..c + 4].copy_from_slice(&tid.to_be_bytes());
                    put16(&mut out, c + 4, match tgt { Tgt::Seg(j) => seg_off(*j), Tgt::Ext(v) => *v });
                    put16(&mut out, c + 6, *fl);
                    *cur.get_mut(&sec).unwrap() += 8;
                }
            }
            for e in &sg.tmc {
                assert!(e.len() == 6, "S12 record is not 6 B");
                let c = cur[&12];
                out[c..c + 6].copy_from_slice(e);
                *cur.get_mut(&12).unwrap() += 6;
            }
            for &(p0, p2, fl) in &sg.signs {
                let c = cur[&11];
                put16(&mut out, c, text_abs(p0));
                put16(&mut out, c + 2, text_abs(p2));
                put16(&mut out, c + 4, fl);
                *cur.get_mut(&11).unwrap() += 6;
            }
        }
        let o = start[4] + rec4 * n4; // sentinel
        out[o..o + self.s4_sentinel.len()].copy_from_slice(&self.s4_sentinel);
        for (f, sec) in fields {
            put16(&mut out, o + f, cur[&sec]);
        }
        // S3
        let (mut g4, mut g5) = (0usize, 0usize);
        let groups: Vec<[usize; 2]> = self.groups.iter().copied().chain([[0, 0]]).collect();
        for (k, [a, b]) in groups.into_iter().enumerate() {
            put16(&mut out, start[3] + 4 * k, start[4] + rec4 * g4);
            put16(&mut out, start[3] + 4 * k + 2, start[5] + rec[5] * g5);
            g4 += a;
            g5 += b;
        }
        // passive sections
        for s in [0usize, 1, 2, 14] {
            for (i, f) in self.passive[&s].iter().enumerate() {
                let o = start[s] + rec[s] * i;
                let vals: Vec<usize> = f
                    .iter()
                    .map(|v| match v {
                        PF::Int(x) => *x,
                        PF::T(rel) => text_start + rel,
                        PF::S(t, idx) => start[*t] + rec[*t] * idx,
                    })
                    .collect();
                if s == 14 {
                    put16(&mut out, o, vals[0]);
                    assert!(vals[1] <= 0xFF && vals[2] <= 0xFF, "struct.pack(\">HBB\") overflow");
                    out[o + 2] = vals[1] as u8;
                    out[o + 3] = vals[2] as u8;
                } else {
                    for (k, v) in vals.iter().enumerate() {
                        put16(&mut out, o + 2 * k, *v);
                    }
                }
            }
        }
        for s in [8usize, 9] {
            for (i, r) in self.raw_sections[&s].iter().enumerate() {
                let o = start[s] + rec[s] * i;
                out[o..o + rec[s]].copy_from_slice(r);
            }
        }
        for (&s, g) in &self.gaps {
            let e = start[s] + (count[s] + (s == 3 || s == 4) as usize) * rec[s];
            out[e..e + g.len()].copy_from_slice(g);
        }
        out[text_start..text_start + self.blob.len()].copy_from_slice(&self.blob);
        out
    }

    // ------------------------------------------------------------------ editing rules
    fn seg_slice(&self, g: usize) -> (usize, usize) {
        let lo: usize = self.groups[..g].iter().map(|x| x[0]).sum();
        (lo, lo + self.groups[g][0])
    }

    fn node_slice(&self, g: usize) -> (usize, usize) {
        let lo: usize = self.groups[..g].iter().map(|x| x[1]).sum();
        (lo, lo + self.groups[g][1])
    }

    /// (bearing, position, side, segment) of the segments at a node, in cycle order.
    fn members(&self, id: usize) -> Vec<(u8, usize, u8, usize)> {
        let mut out = Vec::new();
        for (i, s) in self.segs.iter().enumerate() {
            if s.a == id {
                out.push((s.raw[0x0E], i, 0u8, i));
            }
            if s.b == id {
                out.push((s.raw[0x0F], i, 1u8, i));
            }
        }
        out.sort_by_key(|x| (x.0, x.1, x.2));
        out
    }

    fn rebuild_cycles(&mut self) {
        let mut by_node: HashMap<usize, Vec<(u8, usize, u8, usize)>> = HashMap::new();
        for (i, s) in self.segs.iter().enumerate() {
            by_node.entry(s.a).or_default().push((s.raw[0x0E], i, 0, i));
            by_node.entry(s.b).or_default().push((s.raw[0x0F], i, 1, i));
        }
        let ids: Vec<usize> = self.order5.iter().chain(&self.order6).copied().collect();
        for id in ids {
            let mut m = by_node.get(&id).cloned().unwrap_or_default();
            m.sort_by_key(|x| (x.0, x.1, x.2));
            if m.is_empty() {
                self.nodes[id].first = None;
                continue;
            }
            self.nodes[id].first = Some(m[0].3);
            for k in 0..m.len() {
                let side = m[k].2;
                let s = m[k].3;
                let mut nxt = Some(m[(k + 1) % m.len()].3);
                if self.nodes[id].sec == 6 && m.len() == 1 {
                    nxt = None;
                }
                if side == 0 { self.segs[s].nxt_a = nxt } else { self.segs[s].nxt_b = nxt }
            }
        }
    }

    /// Sort every group's S5 nodes by (x, y) and rebuild all node cycles.
    pub fn normalize(&mut self) {
        let mut out = Vec::new();
        let mut lo = 0;
        for g in 0..self.groups.len() {
            let nn = self.groups[g][1];
            let mut part: Vec<usize> = self.order5[lo.min(self.order5.len())..(lo + nn).min(self.order5.len())].to_vec();
            part.sort_by_key(|&id| (self.nodes[id].u, self.nodes[id].v));
            out.extend(part);
            lo += nn;
        }
        self.order5 = out;
        self.rebuild_cycles();
    }

    fn xy(&self, id: usize) -> (usize, usize) {
        (self.nodes[id].u, self.nodes[id].v)
    }

    /// Violations of the layout rules, as messages (empty = the tile follows all of them).
    pub fn check(&self) -> Vec<String> {
        let mut bad = Vec::new();
        let n_s = self.segs.len();
        if self.groups.iter().map(|g| g[0]).sum::<usize>() != n_s || self.groups.iter().map(|g| g[1]).sum::<usize>() != self.order5.len() {
            bad.push("S3 groups do not cover S4 / S5".to_string());
        }
        let known: BTreeSet<usize> = self.order5.iter().chain(&self.order6).copied().collect();
        for (i, s) in self.segs.iter().enumerate() {
            if !known.contains(&s.a) || !known.contains(&s.b) {
                bad.push(format!("S4[{i}] ends on a node that is not in S5 / S6"));
            } else if !(self.xy(s.a) < self.xy(s.b)) {
                let (a, b) = (self.xy(s.a), self.xy(s.b));
                bad.push(format!("S4[{i}] starts at ({}, {}), ends at ({}, {}): start must have the lower (x, y)", a.0, a.1, b.0, b.1));
            }
            let mut targets: Vec<usize> = Vec::new();
            targets.extend(s.nxt_a);
            targets.extend(s.nxt_b);
            for t in s.turns.iter().chain(&s.tolls) {
                if let Tgt::Seg(j) = &t.1 {
                    targets.push(*j);
                }
            }
            for x in targets {
                if x >= n_s {
                    bad.push(format!("S4[{i}] points at a segment that is not in the tile"));
                }
            }
            for (_tid, tgt, _) in &s.turns {
                if let Tgt::Seg(j) = tgt {
                    if *j < n_s {
                        let t = &self.segs[*j];
                        if ![s.a, s.b].iter().any(|n| *n == t.a || *n == t.b) {
                            bad.push(format!("S10 entry of S4[{i}] targets S4[{j}], no shared node"));
                        }
                    }
                }
            }
        }
        let mut lo = 0;
        for (g, grp) in self.groups.iter().enumerate() {
            let nn = grp[1];
            let nodes = &self.order5[lo.min(self.order5.len())..(lo + nn).min(self.order5.len())];
            let xs: Vec<(usize, usize)> = nodes.iter().map(|&n| self.xy(n)).collect();
            let mut sorted = xs.clone();
            sorted.sort();
            if xs != sorted {
                bad.push(format!("S5 nodes of group {g} are not (x, y)-sorted"));
            }
            lo += nn;
        }
        for g in 0..self.groups.len() {
            let (a, b) = self.seg_slice(g);
            for i in a..b {
                let c = (self.segs[i].raw[0x10] & 15) as usize;
                if c != g {
                    bad.push(format!("S4[{i}] has class {c} but sits in level group {g}"));
                }
            }
            let (a, b) = self.node_slice(g);
            for &id in &self.order5[a.min(self.order5.len())..b.min(self.order5.len())] {
                let cls: Vec<usize> =
                    self.segs.iter().filter(|s| s.a == id || s.b == id).map(|s| (s.raw[0x10] & 15) as usize).collect();
                if let Some(&mn) = cls.iter().min() {
                    if mn != g {
                        let xy = self.xy(id);
                        bad.push(format!("S5 node ({}, {}) has lowest class {mn} but sits in level group {g}", xy.0, xy.1));
                    }
                }
            }
        }
        for &id in self.order5.iter().chain(&self.order6) {
            let m = self.members(id);
            let xy = self.xy(id);
            let nd = &self.nodes[id];
            if m.is_empty() {
                if nd.first.is_some() {
                    bad.push(format!("node ({}, {}) has no segment but points at one", xy.0, xy.1));
                }
                continue;
            }
            if nd.first != Some(m[0].3) {
                bad.push(format!("node ({}, {}): first segment is not the smallest bearing", xy.0, xy.1));
            }
            for (k, &(_, _, side, s)) in m.iter().enumerate() {
                let mut want = Some(m[(k + 1) % m.len()].3);
                if nd.sec == 6 && m.len() == 1 {
                    want = None;
                }
                let have = if side == 0 { self.segs[s].nxt_a } else { self.segs[s].nxt_b };
                if have != want {
                    bad.push(format!("node ({}, {}): next-segment link of S4[{s}] breaks the cycle", xy.0, xy.1));
                }
            }
        }
        bad
    }

    // ------------------------------------------------------------------ views
    fn text(&self, rel: Option<usize>) -> Option<Vec<u8>> {
        let rel = rel?;
        let rest = sl(&self.blob, rel, self.blob.len());
        let end = rest.iter().position(|&b| b == 0).unwrap_or(rest.len());
        Some(rest[..end].to_vec())
    }

    fn node_pos(&self, id: usize) -> (u8, usize) {
        match self.order5.iter().position(|&n| n == id) {
            Some(i) => (5, i),
            None => (6, self.order6.iter().position(|&n| n == id).expect("node is in neither S5 nor S6")),
        }
    }

    pub fn graph(&self) -> Graph {
        let gt = |t: &Tgt| match t {
            Tgt::Seg(j) => GT::Seg(*j),
            Tgt::Ext(v) => GT::Ext(*v),
        };
        let segments = self
            .segs
            .iter()
            .map(|s| SegG {
                raw: s.raw.clone(),
                a: self.node_pos(s.a),
                b: self.node_pos(s.b),
                next_a: s.nxt_a,
                next_b: s.nxt_b,
                shape: s.shape.clone(),
                turns: s.turns.iter().map(|(tid, g, fl)| (*tid, gt(g), *fl)).collect(),
                tolls: s.tolls.iter().map(|(tid, g, fl)| (*tid, gt(g), *fl)).collect(),
                tmc: s.tmc.clone(),
                signs: s.signs.iter().map(|&(a, b, fl)| (self.text(a), self.text(b), fl)).collect(),
                name: s.name,
            })
            .collect();
        let passive = self
            .passive
            .iter()
            .map(|(&s, recs)| {
                let recs = recs
                    .iter()
                    .map(|f| {
                        f.iter()
                            .map(|v| match v {
                                PF::Int(x) => PG::Int(*x),
                                PF::T(rel) => PG::Text(self.text(Some(*rel)).unwrap()),
                                PF::S(t, i) => PG::S(*t, *i),
                            })
                            .collect()
                    })
                    .collect();
                (s, recs)
            })
            .collect();
        Graph {
            tile_id: self.tile_id,
            header: sl(&self.prolog, 68, self.prolog.len()).to_vec(),
            segments,
            nodes5: self.order5.iter().map(|&id| { let n = &self.nodes[id]; (n.u, n.v, n.flags, n.first) }).collect(),
            nodes6: self.order6.iter().map(|&id| { let n = &self.nodes[id]; (n.u, n.v, n.flags, n.first, n.ext) }).collect(),
            groups: self.groups.clone(),
            passive,
            raw: self.raw_sections.clone(),
            gaps: self.gaps.clone(),
            blob: self.blob.clone(),
            extra_sectors: self.extra_sectors,
        }
    }

    // ------------------------------------------------------------------ geometry
    /// lon/lat of a tile-grid point (`TileFrame.to_wgs84`).
    pub fn lonlat(&self, u: usize, v: usize) -> (f64, f64) {
        let f = self.frame.expect("tile has no frame");
        let x = f.x0 + ((u as i64) << VERTEX_SHIFT);
        let y = f.y0 + ((v as i64) << VERTEX_SHIFT);
        (x as f64 / K + LON_ORIGIN, y as f64 / K + LAT_ORIGIN)
    }

    /// lon/lat of a segment: start node, shape points, end node.
    pub fn polyline(&self, seg: &Seg) -> Vec<(f64, f64)> {
        let mut pts = vec![self.xy(seg.a)];
        for e in &seg.shape {
            assert!(e.len() >= 4, "struct.unpack_from(\">HH\") needs 4 bytes");
            pts.push((be16(e, 0) as usize, be16(e, 2) as usize));
        }
        pts.push(self.xy(seg.b));
        pts.into_iter().map(|(u, v)| self.lonlat(u, v)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_end_matches_python() {
        let mut d = vec![0u8; 20];
        d[10] = b'x';
        d[11] = 0;
        assert_eq!(text_end(&d, 5), 11); // last non-zero at 10, closing NUL at 11
        assert_eq!(text_end(&d, 12), 11); // empty blob: start - 1
        assert_eq!(text_end(&[0u8; 8], 3), 2);
        let mut e = vec![0u8; 8];
        e[7] = 1;
        assert_eq!(text_end(&e, 2), 7); // clamped to len - 1
    }

    #[test]
    fn floor_divmod_is_python_divmod() {
        assert_eq!(floor_divmod(-5, 4), (-2, 3));
        assert_eq!(floor_divmod(8, 4), (2, 0));
    }
}
