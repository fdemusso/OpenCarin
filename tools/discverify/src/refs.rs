//! References into a type 0x00 tile from other blocks, and how to rewrite them after the tile was edited:
//! port of `carin/parser/refs.py` (`OffsetMap`, `patch_0e`, `patch_10`, `patch_17`, `patch_04`).
//!
//! Who points into a street tile (`docs/carindb/03-road-network.md` 6.7):
//! - `0x0E` S2 link: u32 BLOCK_ID at +16, u16 S4 offset at +20, u16 count at +22 (a run of consecutive S4 records)
//! - `0x10` street directory entry (u32 BLOCK_ID, u16 S4 offset, u16 flag), 8 bytes, in section 4
//! - `0x17` TMC location: x, y (u32), idA, idB (u32), offA, offB (u16)
//! - `0x04` house numbers: one 10-byte record per S4 record, in S4 order
//! - `0x00` neighbours (S6 twins) and `0x09` / `0x03` S8 (BLOCK_ID only): not patched here, as in the Python.
//!
//! Python's `OffsetMap.capture` / `finish` follow the tile's objects by identity. The Rust `Tile00` has no edit
//! API yet, so `finish` takes the origin of every new segment (`seg_origin[new index] = old index`); nodes keep
//! their arena index, which is their identity.
use crate::house::{self, Range};
use crate::tile00::Tile00;
use std::collections::{BTreeMap, HashMap};

const S4_REC: i64 = 32;
const T_DESC_BASE: u16 = 0x05;
const T_REC_S2_0E: u16 = 0x42;
const T_REC_S4: u16 = 0x08;
const T_REC_S6: u16 = 0x06;
const NONE: u16 = 0x7FFF;

pub type Patched = Result<(Vec<u8>, Vec<String>), String>;

/// Old in-tile offset -> new offset for the S4 records and S6 nodes of an edited tile.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OffsetMap {
    /// old S4 start
    pub seg_base: i64,
    /// old S4 offsets, in index order
    pub seg_order: Vec<i64>,
    /// old offset -> new offset (None = record removed)
    pub seg_new: BTreeMap<i64, Option<i64>>,
    /// old offset -> S2 record index (street)
    pub seg_name: BTreeMap<i64, i64>,
    pub s6_new: BTreeMap<i64, i64>,
    pub new_seg_base: i64,
    /// new S4 offsets in new index order, as the old offset or None for new records
    pub new_order: Vec<Option<i64>>,
    pub new_count: i64,
    /// arena id of an S6 node -> its old offset (kept between `capture` and `finish`)
    old_s6: HashMap<usize, i64>,
}

impl OffsetMap {
    /// Snapshot of an untouched tile; call `finish` after the edit.
    pub fn capture(t: &Tile00) -> OffsetMap {
        let (_, start, _) = t.layout();
        let (rec4, rec6) = (t.table[&T_REC_S4] as i64, t.table[&T_REC_S6] as i64);
        let mut m = OffsetMap { seg_base: start[4] as i64, ..Default::default() };
        for (i, s) in t.segs.iter().enumerate() {
            let o = start[4] as i64 + rec4 * i as i64;
            m.seg_order.push(o);
            m.seg_name.insert(o, s.name as i64);
        }
        for (i, &id) in t.order6.iter().enumerate() {
            m.old_s6.insert(id, start[6] as i64 + rec6 * i as i64);
        }
        m
    }

    /// Fill in the new offsets from the edited tile. `seg_origin[i]` is the old index of the segment now at index `i`
    /// (None for a new segment).
    pub fn finish(mut self, t: &Tile00, seg_origin: &[Option<usize>]) -> OffsetMap {
        let (_, start, _) = t.layout();
        let (rec4, rec6) = (t.table[&T_REC_S4] as i64, t.table[&T_REC_S6] as i64);
        self.new_seg_base = start[4] as i64;
        self.new_count = t.segs.len() as i64;
        self.seg_new = self.seg_order.iter().map(|&o| (o, None)).collect();
        self.new_order.clear();
        for (i, origin) in seg_origin.iter().enumerate().take(t.segs.len()) {
            let old = origin.map(|k| self.seg_order[k]);
            if let Some(o) = old {
                self.seg_new.insert(o, Some(start[4] as i64 + rec4 * i as i64));
            }
            self.new_order.push(old);
        }
        let new6: HashMap<usize, i64> = t.order6.iter().enumerate().map(|(i, &id)| (id, start[6] as i64 + rec6 * i as i64)).collect();
        self.s6_new = self.old_s6.iter().filter_map(|(id, &o)| new6.get(id).map(|&n| (o, n))).collect();
        self
    }

    /// Index of the old S4 record at `off`.
    pub fn index(&self, off: i64) -> Result<usize, String> {
        let (i, r) = ((off - self.seg_base).div_euclid(S4_REC), (off - self.seg_base).rem_euclid(S4_REC));
        if r != 0 || i < 0 || i as usize >= self.seg_order.len() {
            return Err(format!("{off} is not an S4 record boundary of the old tile"));
        }
        Ok(i as usize)
    }

    /// New (offset, count) of a run of consecutive old records; None if none of them is left.
    /// The surviving records must still be consecutive.
    pub fn run(&self, off: i64, count: i64) -> Result<Option<(i64, i64)>, String> {
        let i = self.index(off)?;
        let mut keep = Vec::new();
        for k in i..i + count as usize {
            let o = *self.seg_order.get(k).ok_or_else(|| "list index out of range".to_string())?;
            if let Some(n) = self.seg_new[&o] {
                keep.push(n);
            }
        }
        if keep.is_empty() {
            return Ok(None);
        }
        if keep.windows(2).any(|w| w[1] - w[0] != S4_REC) {
            return Err(format!("run at {off} (+{count}) is no longer consecutive after the edit"));
        }
        Ok(Some((keep[0], keep.len() as i64)))
    }

    /// New offset of one old record; a removed record is replaced by the nearest surviving record of the same
    /// street (S2 record), None if the street has none left in the tile.
    pub fn target(&self, off: i64) -> Result<Option<i64>, String> {
        let new = *self.seg_new.get(&off).ok_or_else(|| format!("KeyError {off}"))?;
        if new.is_some() {
            return Ok(new);
        }
        let i = self.index(off)? as i64;
        let name = self.seg_name[&off];
        let mut best: Option<(i64, i64)> = None;
        for (k, o) in self.seg_order.iter().enumerate() {
            let k = k as i64;
            if let Some(n) = self.seg_new[o] {
                if self.seg_name[o] == name && best.is_none_or(|b| (k - i).abs() < (b.0 - i).abs()) {
                    best = Some((k, n));
                }
            }
        }
        Ok(best.map(|b| b.1))
    }
}

fn u16at(d: &[u8], o: usize) -> Result<u16, String> {
    d.get(o..o + 2).map(|b| u16::from_be_bytes([b[0], b[1]])).ok_or_else(|| format!("read at {o} outside the block ({} bytes)", d.len()))
}

fn u32at(d: &[u8], o: usize) -> Result<u32, String> {
    d.get(o..o + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]])).ok_or_else(|| format!("read at {o} outside the block ({} bytes)", d.len()))
}

fn put16(out: &mut [u8], o: usize, v: i64) -> Result<(), String> {
    if !(0..=0xFFFF).contains(&v) {
        return Err(format!("struct.pack(\">H\") overflow: {v}"));
    }
    let dst = out.get_mut(o..o + 2).ok_or_else(|| format!("write at {o} outside the block"))?;
    dst.copy_from_slice(&(v as u16).to_be_bytes());
    Ok(())
}

fn stored_range(lo: u16, hi: u16) -> Range {
    if lo == NONE && hi == NONE {
        None
    } else {
        Some((lo as i64, hi as i64))
    }
}

fn stored_ranges(d: &[u8], o: usize) -> Result<(Range, Range), String> {
    let f: Vec<u16> = (0..4).map(|k| u16at(d, o + 2 * k)).collect::<Result<_, _>>()?;
    Ok((stored_range(f[0], f[1]), stored_range(f[2], f[3])))
}

fn pack_ranges(out: &mut [u8], o: usize, r: (Range, Range)) -> Result<(), String> {
    let pair = |x: Range| x.unwrap_or((NONE as i64, NONE as i64));
    let (e, od) = (pair(r.0), pair(r.1));
    for (k, v) in [e.0, e.1, od.0, od.1].into_iter().enumerate() {
        put16(out, o + 2 * k, v)?;
    }
    Ok(())
}

/// Rewrite the S4 offset / count of every S2 link of a `0x0E` block that points at `tile_id`.
///
/// `houses` = (old, new) records of the tile's `0x04` block. A link's house-number ranges (+8..+14) are the
/// envelope of its run's `0x04` records (docs 6.4); where they were before the edit and the run changed, they are
/// set to the envelope of the new run.
pub fn patch_0e(payload: &[u8], table: &HashMap<u16, u16>, tile_id: u32, m: &OffsetMap, houses: Option<(&[house::Seg], &[house::Seg])>) -> Patched {
    let (mut out, mut notes) = (payload.to_vec(), Vec::new());
    let (base, rec) = (table[&T_DESC_BASE] as usize, table[&T_REC_S2_0E] as usize);
    let (e2_off, e2_cnt) = (u16at(payload, base + 8)? as usize, u16at(payload, base + 10)? as usize);
    for i in 0..e2_cnt {
        let b = e2_off + i * rec;
        let (bid, off, cnt) = (u32at(payload, b + 16)?, u16at(payload, b + 20)? as i64, u16at(payload, b + 22)? as i64);
        if bid != tile_id {
            continue;
        }
        let new = m.run(off, cnt)?.ok_or_else(|| format!("0x0E S2 link {i}: every record of the run (offset {off}, {cnt}) was removed"))?;
        if new != (off, cnt) {
            put16(&mut out, b + 20, new.0)?;
            put16(&mut out, b + 22, new.1)?;
            notes.push(format!("S2[{i}] ({off},{cnt}) -> {new:?}"));
        }
        if let Some((old_h, new_h)) = houses {
            let old_i = m.index(off)? as i64;
            let new_i = (new.0 - m.new_seg_base).div_euclid(S4_REC);
            let stored = stored_ranges(payload, b + 8)?;
            let was = house::run_envelope(old_h, old_i, cnt) == stored;
            let now = house::run_envelope(new_h, new_i, new.1);
            if was && now != stored {
                pack_ranges(&mut out, b + 8, now)?;
                notes.push(format!("S2[{i}] house numbers {stored:?} -> {now:?}"));
            }
        }
    }
    Ok((out, notes))
}

/// Rewrite the S4 offset of every street-directory entry (section 4, 8 bytes) of a `0x10` block naming `tile_id`.
pub fn patch_10(payload: &[u8], table: &HashMap<u16, u16>, tile_id: u32, m: &OffsetMap) -> Patched {
    let (mut out, mut notes) = (payload.to_vec(), Vec::new());
    let d = table[&T_DESC_BASE] as usize + 16;
    let (s4, n4) = (u16at(payload, d)? as usize, u16at(payload, d + 2)? as usize);
    for k in 0..n4 {
        let o = s4 + 8 * k;
        let (bid, off) = (u32at(payload, o)?, u16at(payload, o + 4)? as i64);
        u16at(payload, o + 6)?;
        if bid != tile_id {
            continue;
        }
        let new = m.target(off)?.ok_or_else(|| format!("0x10 entry {k}: street of the removed record at {off} has no record left"))?;
        if new != off {
            put16(&mut out, o + 4, new)?;
            let removed = m.seg_new[&off].is_none();
            notes.push(format!("entry {k}: {off} -> {new}{}", if removed { " (record removed, same street)" } else { "" }));
        }
    }
    Ok((out, notes))
}

/// Rewrite the S4 offsets of the TMC location records of a `0x17` block: x, y, idA, idB, offA, offB
/// (u32 u32 u32 u32 u16 u16). Like the Python this finds the BLOCK_ID by a byte search, not by record.
pub fn patch_17(payload: &[u8], tile_id: u32, m: &OffsetMap) -> Patched {
    let (mut out, mut notes) = (payload.to_vec(), Vec::new());
    let pat = tile_id.to_be_bytes();
    let find = |from: usize| -> Option<usize> { payload.get(from..)?.windows(4).position(|w| w == pat).map(|p| p + from) };
    let mut p = find(0);
    while let Some(pos) = p {
        let prev = if pos >= 4 { u32at(payload, pos - 4)? } else { 0 };
        let as_a = (prev >> 24) == 0x0D; // a y coordinate precedes idA
        let o = pos + if as_a { 8 } else { 6 };
        let off = u16at(payload, o)? as i64;
        if off != 0 {
            let new = m.target(off)?.ok_or_else(|| format!("0x17 record at {pos:#x}: offset {off} has no surviving record"))?;
            if new != off {
                put16(&mut out, o, new)?;
                notes.push(format!("{pos:#x} id{}: {off} -> {new}", if as_a { 'A' } else { 'B' }));
            }
        }
        p = find(pos + 4);
    }
    Ok((out, notes))
}

/// Reorder a `0x04` block's house-number records to the edited tile: one 10-byte record per S4 record. Removed
/// records are dropped (their numbers are lost), new ones carry no numbers. The block keeps its length.
pub fn patch_04(payload: &[u8], m: &OffsetMap) -> Patched {
    let (off0, n) = (u16at(payload, 8)? as usize, u16at(payload, 10)? as usize);
    if n != m.seg_order.len() {
        return Err(format!("0x04 holds {n} records, the tile had {}", m.seg_order.len()));
    }
    let recs: Vec<&[u8]> = (0..n).map(|i| payload.get(off0 + 10 * i..off0 + 10 * (i + 1)).unwrap_or(&[])).collect();
    let old_index: HashMap<i64, usize> = m.seg_order.iter().enumerate().map(|(i, &o)| (o, i)).collect();
    let mut empty = Vec::new();
    for v in [NONE, NONE, NONE, NONE, 0] {
        empty.extend(v.to_be_bytes());
    }
    let new: Vec<&[u8]> = m.new_order.iter().map(|o| o.map_or(&empty[..], |o| recs[old_index[&o]])).collect();
    let lost = m.seg_new.iter().filter(|(_, nw)| nw.is_none()).filter(|(o, _)| recs[old_index[o]] != &empty[..]).count();
    let notes = vec![format!("{} -> {} records; {lost} removed record(s) had house numbers", recs.len(), new.len())];
    let tail = payload.get(off0 + 10 * n..).unwrap_or(&[]);
    let mut out = payload[..off0.min(payload.len())].to_vec();
    out.extend(new.iter().flat_map(|r| r.iter().copied()));
    out.extend_from_slice(tail);
    if out.len() > payload.len() {
        let extra = out.len() - payload.len();
        if out[payload.len()..].iter().any(|&b| b != 0) || extra > tail.len() || tail[tail.len() - extra..].iter().any(|&b| b != 0) {
            return Err("the grown 0x04 block no longer fits its decoded size".into());
        }
        out.truncate(payload.len());
    }
    out.resize(payload.len(), 0);
    put16(&mut out, 10, new.len() as i64)?;
    Ok((out, notes))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Five records of one street each unless `names` says otherwise; `new[i]` = new offset of old record i.
    fn map(base: i64, new: &[Option<i64>], names: &[i64]) -> OffsetMap {
        let order: Vec<i64> = (0..new.len() as i64).map(|i| base + 32 * i).collect();
        let mut m = OffsetMap { seg_base: base, seg_order: order.clone(), new_seg_base: base, ..Default::default() };
        for (i, &o) in order.iter().enumerate() {
            m.seg_new.insert(o, new[i]);
            m.seg_name.insert(o, names[i]);
        }
        m.new_order = (0..new.len()).map(|_| None).collect();
        let mut kept: Vec<(i64, i64)> = order.iter().filter_map(|&o| m.seg_new[&o].map(|n| (n, o))).collect();
        kept.sort();
        m.new_order = kept.iter().map(|k| Some(k.1)).collect();
        m.new_count = kept.len() as i64;
        m
    }

    #[test]
    fn runs_and_redirects_follow_the_python_rules() {
        // record 1 removed, the others close up: 0 -> b, 2 -> b+32, 3 -> b+64
        let b = 1000;
        let m = map(b, &[Some(b), None, Some(b + 32), Some(b + 64)], &[7, 7, 8, 9]);
        assert_eq!(m.run(b, 3), Ok(Some((b, 2))));
        assert_eq!(m.run(b + 32, 1), Ok(None));
        assert_eq!(m.target(b + 32), Ok(Some(b))); // same street (7) as record 0
        assert_eq!(m.target(b + 96), Ok(Some(b + 64)));
        assert!(m.run(b + 5, 1).is_err());
        // a street with no survivor
        let m = map(b, &[None, Some(b)], &[1, 2]);
        assert_eq!(m.target(b), Ok(None));
        // survivors that are no longer consecutive
        let m = map(b, &[Some(b), Some(b + 64), Some(b + 128)], &[1, 1, 1]);
        assert!(m.run(b, 3).unwrap_err().contains("no longer consecutive"));
    }

    #[test]
    fn patch_04_reorders_records() {
        let b = 0x100;
        let m = map(b, &[None, Some(b), Some(b + 32)], &[1, 2, 3]);
        let rec = |i: u16| [i * 10 + 1, NONE, i * 10 + 3, NONE, 2].iter().flat_map(|v| v.to_be_bytes()).collect::<Vec<u8>>();
        let mut p = vec![0u8; 16 + 30 + 64];
        p[8..12].copy_from_slice(&[0, 0x10, 0, 3]);
        for i in 0..3u16 {
            p[0x10 + 10 * i as usize..0x10 + 10 * (i as usize + 1)].copy_from_slice(&rec(i));
        }
        let (out, notes) = patch_04(&p, &m).unwrap();
        assert_eq!(out.len(), p.len());
        assert!(notes[0].starts_with("3 -> 2 records; 1 removed record(s) had house numbers"));
        assert_eq!(&out[0x10..0x1A], &rec(1)[..]);
        assert_eq!(&out[0x1A..0x24], &rec(2)[..]);
        assert_eq!(&out[10..12], &[0, 2]);
        assert!(patch_04(&p[..], &map(b, &[Some(b)], &[1])).is_err());
    }

    fn unhex(s: &str) -> Vec<u8> {
        (0..s.len() / 2).map(|k| u8::from_str_radix(&s[2 * k..2 * k + 2], 16).unwrap()).collect()
    }

    fn side(v: &serde_json::Value) -> Range {
        v.as_array().map(|a| (a[0].as_i64().unwrap(), a[1].as_i64().unwrap()))
    }

    fn hs(v: &serde_json::Value) -> Vec<house::Seg> {
        v.as_array().unwrap().iter().map(|x| house::Seg { side_a: side(&x["a"]), side_b: side(&x["b"]), scheme: x["s"].as_u64().unwrap() as u16 }).collect()
    }

    /// Replays `tests/refs_fixture.py`: the Rust patchers must write the same bytes and fail with the same text as `carin/parser/refs.py`.
    #[test]
    #[ignore = "needs the JSON of tests/refs_fixture.py: REFS_FIXTURE, else target/refs_fixture.json"]
    fn matches_python_on_random_edits() {
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(std::env::var("REFS_FIXTURE").unwrap_or_else(|_| "target/refs_fixture.json".into())).unwrap()).unwrap();
        let table: HashMap<u16, u16> = [(0x05, 8), (0x42, 24)].into_iter().collect();
        let (tile, mut n_ok, mut n_err) = (0x4C184F18u32, 0, 0);
        let check = |what: &str, i: usize, want: &serde_json::Value, got: Patched| match (want["k"].as_str().unwrap(), got) {
            ("ok", Ok((out, notes))) => {
                assert_eq!(out, unhex(want["out"].as_str().unwrap()), "case {i} {what}: bytes");
                assert_eq!(notes.len() as u64, want["n"].as_u64().unwrap(), "case {i} {what}: notes");
            }
            ("err", Err(e)) => assert_eq!(e, want["msg"].as_str().unwrap(), "case {i} {what}: error text"),
            ("exc", Err(_)) => {}
            (k, g) => panic!("case {i} {what}: Python says {k}, Rust says {g:?}"),
        };
        for (i, c) in v.as_array().unwrap().iter().enumerate() {
            let mj = &c["map"];
            let pairs = |k: &str| -> Vec<(i64, Option<i64>)> { mj[k].as_array().unwrap().iter().map(|p| (p[0].as_i64().unwrap(), p[1].as_i64())).collect() };
            let m = OffsetMap {
                seg_base: mj["seg_base"].as_i64().unwrap(),
                seg_order: mj["seg_order"].as_array().unwrap().iter().map(|x| x.as_i64().unwrap()).collect(),
                seg_new: pairs("seg_new").into_iter().collect(),
                seg_name: pairs("seg_name").into_iter().map(|(k, v)| (k, v.unwrap())).collect(),
                new_seg_base: mj["new_seg_base"].as_i64().unwrap(),
                new_order: mj["new_order"].as_array().unwrap().iter().map(|x| x.as_i64()).collect(),
                new_count: mj["new_count"].as_i64().unwrap(),
                ..Default::default()
            };
            for q in c["queries"].as_array().unwrap() {
                let (off, cnt) = (q["off"].as_i64().unwrap(), q["cnt"].as_i64().unwrap());
                match (q["run"]["k"].as_str().unwrap(), m.run(off, cnt)) {
                    ("ok", Ok(r)) => assert_eq!(r.map(|(a, b)| vec![a, b]), q["run"]["v"].as_array().map(|a| a.iter().map(|x| x.as_i64().unwrap()).collect()), "case {i} run"),
                    ("err", Err(e)) => assert_eq!(e, q["run"]["msg"].as_str().unwrap()),
                    ("exc", Err(_)) => {}
                    (k, g) => panic!("case {i} run({off},{cnt}): Python {k}, Rust {g:?}"),
                }
                match (q["target"]["k"].as_str().unwrap(), m.target(off)) {
                    ("ok", Ok(t)) => assert_eq!(t, q["target"]["v"].as_i64(), "case {i} target"),
                    ("err", Err(e)) => assert_eq!(e, q["target"]["msg"].as_str().unwrap()),
                    ("exc", Err(_)) => {}
                    (k, g) => panic!("case {i} target({off}): Python {k}, Rust {g:?}"),
                }
            }
            let houses = c["p0e"]["houses"].as_array().map(|h| (hs(&h[0]), hs(&h[1])));
            let p = unhex(c["p0e"]["payload"].as_str().unwrap());
            check("0x0E", i, &c["p0e"]["res"], patch_0e(&p, &table, tile, &m, houses.as_ref().map(|h| (&h.0[..], &h.1[..]))));
            check("0x10", i, &c["p10"]["res"], patch_10(&unhex(c["p10"]["payload"].as_str().unwrap()), &table, tile, &m));
            check("0x17", i, &c["p17"]["res"], patch_17(&unhex(c["p17"]["payload"].as_str().unwrap()), tile, &m));
            check("0x04", i, &c["p04"]["res"], patch_04(&unhex(c["p04"]["payload"].as_str().unwrap()), &m));
            for k in ["p0e", "p10", "p17", "p04"] {
                if c[k]["res"]["k"] == "ok" {
                    n_ok += 1
                } else {
                    n_err += 1
                }
            }
        }
        eprintln!("{} cases, {n_ok} patches written, {n_err} refused, all as in the Python", v.as_array().unwrap().len());
    }

    #[test]
    fn patch_17_finds_both_id_positions() {
        let b = 0x40;
        let m = map(b, &[None, Some(b)], &[1, 1]);
        let id = 0x4c184f18u32;
        let mut p = vec![0u8; 64];
        // record: x, y (0x0D... precedes idA), idA, idB, offA, offB
        p[4..8].copy_from_slice(&0x0D00_0001u32.to_be_bytes());
        p[8..12].copy_from_slice(&id.to_be_bytes());
        p[12..16].copy_from_slice(&0x1234_5678u32.to_be_bytes());
        p[16..18].copy_from_slice(&(b as u16 + 32).to_be_bytes()); // offA names record 1, which moves to b
        let (out, notes) = patch_17(&p, id, &OffsetMap { ..m.clone() }).unwrap();
        assert_eq!(notes.len(), 1);
        assert_eq!(&out[16..18], &(b as u16).to_be_bytes());
    }
}
