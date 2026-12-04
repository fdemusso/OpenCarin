//! `--geometry` part of `discverify tmc-index`: 0x19 -> 0x00 tile links and the 100 m key projection
//! (check_geometry in tools/verify/check_tmc_index.py). Needs the CF=1 decoder for 0x00 tiles.
use crate::cf1;
use crate::disc::{be16, be32, bei16, inflate, quietly, Disc};
use crate::tmcindex::{Fails, K};
use std::collections::{BTreeMap, HashMap};

const STEP: f64 = 100.0; // metres per key step
const R_EARTH: f64 = 6_371_000.0;
const VERTEX_SHIFT: u32 = 6;
const N_SECTIONS: usize = 15;
const T_DESC_BASE: u16 = 0x05;
const T_REC_S4: u16 = 0x08;
const T_REC_S7: u16 = 0x0C;
const T_REC_S0: u16 = 0x40;

/// RECORD_SIZE_TABLE of the superblock and DB-REL (CarinVolume.layout / db_rel).
pub fn layout_table(disc: &Disc) -> (HashMap<u16, u16>, u16) {
    let sb = disc.raw(0, 2);
    let (off, count) = (be16(sb, 0x28) as usize, be16(sb, 0x2A) as usize);
    let t = (0..count).map(|i| (be16(sb, off + 4 * i), be16(sb, off + 4 * i + 2))).collect();
    (t, be16(sb, 0x1A))
}

pub fn shape_pointer_score(data: &[u8], table: &HashMap<u16, u16>) -> Option<f64> {
    let desc = table.get(&T_DESC_BASE).copied().unwrap_or(8) as usize;
    let rec4 = table.get(&T_REC_S4).copied().unwrap_or(0) as usize;
    let rec7 = table.get(&T_REC_S7).copied().unwrap_or(6) as usize;
    if rec4 == 0 || data.len() < desc + 32 {
        return None;
    }
    let (s4, n4) = (be16(data, desc + 16) as usize, be16(data, desc + 18) as usize);
    let (s7, n7) = (be16(data, desc + 28) as usize, be16(data, desc + 30) as usize);
    if n4 < 3 || n7 < 3 || s4 + rec4 * n4 > data.len() {
        return None;
    }
    let ptr: Vec<i64> = (0..n4).map(|i| be16(data, s4 + rec4 * i + 4) as i64).collect();
    let end7 = (s7 + rec7 * n7) as i64;
    let mono = ptr.windows(2).filter(|w| w[0] <= w[1]).count() as f64 / (n4 - 1) as f64;
    let inside = ptr.iter().filter(|p| s7 as i64 <= **p && **p <= end7).count() as f64 / n4 as f64;
    let steps: Vec<i64> = ptr.windows(2).filter(|w| w[0] != w[1]).map(|w| w[1] - w[0]).collect();
    let whole = if steps.is_empty() {
        1.0
    } else {
        steps.iter().filter(|s| s.rem_euclid(rec7 as i64) == 0).count() as f64 / steps.len() as f64
    };
    Some((mono + inside + whole) / 3.0)
}

pub fn name_pointer_score(data: &[u8], table: &HashMap<u16, u16>) -> Option<f64> {
    let desc = table.get(&T_DESC_BASE).copied().unwrap_or(8) as usize;
    let rec2 = table.get(&T_REC_S0).copied().unwrap_or(0) as usize;
    if rec2 == 0 || data.len() < desc + 12 {
        return None;
    }
    let (s2, n2) = (be16(data, desc + 8) as usize, be16(data, desc + 10) as usize);
    if s2 + rec2 * n2 > data.len() {
        return None;
    }
    let ptrs: Vec<usize> = (0..n2).map(|i| be16(data, s2 + rec2 * i) as usize).filter(|p| *p != 0).collect();
    if ptrs.len() < 3 {
        return None;
    }
    let is_string = |p: usize| -> bool {
        if !(0 < p && p < data.len()) || data[p - 1] != 0 {
            return false;
        }
        match data[p..].iter().position(|&c| c == 0) {
            Some(n) if n > 0 => data[p..p + n].iter().all(|&c| c >= 0x20 && c != 0x7F),
            _ => false,
        }
    };
    Some(ptrs.iter().filter(|p| is_string(**p)).count() as f64 / ptrs.len() as f64)
}

/// `cf1.probe.detect_subrel`: the candidate (8 or 9) under which the sampled blocks decode best.
pub fn detect_subrel(raws: &[&[u8]], table: &HashMap<u16, u16>, dbrel: u16) -> u16 {
    let (mut best, mut best_score) = (9u16, -1.0f64);
    for subrel in [8u16, 9] {
        let mut scores = Vec::new();
        for raw in raws {
            match quietly(|| cf1::decode_block(raw, table, dbrel, subrel)) {
                Err(_) => scores.push(0.0),
                Ok(data) => {
                    let parts: Vec<f64> = [shape_pointer_score(&data, table), name_pointer_score(&data, table)].into_iter().flatten().collect();
                    if !parts.is_empty() {
                        scores.push(parts.iter().sum::<f64>() / parts.len() as f64);
                    }
                }
            }
        }
        if !scores.is_empty() {
            let score = scores.iter().sum::<f64>() / scores.len() as f64;
            if score > best_score {
                best = subrel;
                best_score = score;
            }
        }
    }
    best
}

/// `CarinVolume.calibrate(sample=48)`.
pub fn calibrate(disc: &Disc, table: &HashMap<u16, u16>, dbrel: u16, sb_subrel: u16) -> u16 {
    let mut heads: Vec<(u32, u32)> = Vec::new();
    disc.walk_strict(|v, h| {
        if h.btype == 0x00 && h.cf & 1 == 1 {
            heads.push((v as u32, h.bid & 0xFF));
        }
    });
    if heads.is_empty() {
        return sb_subrel;
    }
    let step = (heads.len() / 48).max(1);
    let raws: Vec<&[u8]> = heads.iter().step_by(step).take(48).map(|(s, l)| disc.raw(*s as usize, *l as usize)).collect();
    detect_subrel(&raws, table, dbrel)
}

/// (x0, y0) of the tile frame, or None (`geometry.tile_frame`).
pub fn tile_frame(data: &[u8], table: &HashMap<u16, u16>) -> Option<(i64, i64)> {
    tile_frame_full(data, table).map(|f| (f.0, f.1))
}

/// (x0, y0, width, height) of the tile frame, or None (`geometry.tile_frame`).
pub fn tile_frame_full(data: &[u8], table: &HashMap<u16, u16>) -> Option<(i64, i64, i64, i64)> {
    let desc = table.get(&T_DESC_BASE).copied().unwrap_or(8) as usize;
    let b = desc + 4 * N_SECTIONS;
    let (f0, f1, f2, f3) = (be32(data, b) as i64, be32(data, b + 4) as i64, be32(data, b + 8) as i64, be32(data, b + 12) as i64);
    let (w, h) = (f2 - f0, f3 - f1);
    if w > 0 && h > 0 && (w == h || w == 2 * h || h == 2 * w) {
        return Some((f0, f1, w, h));
    }
    let span = f2 - f0;
    if span <= 0 {
        return None;
    }
    let (s7, n7) = sections(data, table)[7];
    let rec7 = table.get(&T_REC_S7).copied().unwrap_or(6) as usize;
    let (mut mx, mut my) = (0i64, 0i64);
    for i in 0..n7 {
        let p = s7 + rec7 * i;
        if p + 4 > data.len() {
            break;
        }
        mx = mx.max(be16(data, p) as i64);
        my = my.max(be16(data, p + 2) as i64);
    }
    let width = if (mx << VERTEX_SHIFT) <= span { span } else { 2 * span };
    let height = if (my << VERTEX_SHIFT) <= span { span } else { 2 * span };
    if (mx << VERTEX_SHIFT) > width || (my << VERTEX_SHIFT) > height {
        return None;
    }
    Some((f1 - width, f0, width, height))
}

pub fn sections(data: &[u8], table: &HashMap<u16, u16>) -> Vec<(usize, usize)> {
    let desc = table.get(&T_DESC_BASE).copied().unwrap_or(8) as usize;
    (0..N_SECTIONS).map(|i| (be16(data, desc + 4 * i) as usize, be16(data, desc + 4 * i + 2) as usize)).collect()
}

/// Least squares key = a * feature + b with 4-sigma trimming. Returns (a, b, sd).
pub fn fit(pairs: &[(f64, f64)]) -> (f64, f64, f64) {
    let mut keep: Vec<(f64, f64)> = pairs.to_vec();
    let (mut a, mut b, mut sd) = (0.0, 0.0, 0.0);
    for _ in 0..3 {
        let n = keep.len() as f64;
        let mf = keep.iter().map(|p| p.0).sum::<f64>() / n;
        let mk = keep.iter().map(|p| p.1).sum::<f64>() / n;
        a = keep.iter().map(|p| (p.0 - mf) * (p.1 - mk)).sum::<f64>() / keep.iter().map(|p| (p.0 - mf).powi(2)).sum::<f64>();
        b = mk - a * mf;
        sd = (keep.iter().map(|p| (p.1 - a * p.0 - b).powi(2)).sum::<f64>() / n).sqrt();
        keep = pairs.iter().copied().filter(|p| (p.1 - a * p.0 - b).abs() < 4.0 * sd).collect();
    }
    (a, b, sd)
}

/// Python's `{:,.0f}`.
pub fn thousands(v: f64) -> String {
    let s = format!("{:.0}", v.abs());
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if v < 0.0 { format!("-{out}") } else { out }
}

enum Rec {
    NoTile,
    BadTile,
    BadS4,
    Ok { fx: (f64, f64), fy: (f64, f64) },
}

/// Decode the block at `sector` (CF 0 / 2 / 1) the way `CarinVolume.block(sector).data` does.
/// None = no data (unsupported or undecodable CF=1 block).
pub fn tile_data(disc: &Disc, sector: u32, table: &HashMap<u16, u16>, dbrel: u16, subrel: u16) -> (u16, Option<Vec<u8>>) {
    let head = disc.raw(sector as usize, 1);
    let bid = be32(head, 0);
    assert!(bid >> 8 == sector, "sector {sector}: BLOCK_ID says {}", bid >> 8);
    let (t, cf) = (be16(head, 4), head[6]);
    let raw = disc.raw(sector as usize, (bid & 0xFF) as usize);
    let data = match cf {
        0 => Some(raw.to_vec()),
        2 => {
            let mut body = Vec::new();
            assert!(inflate(raw, &mut body), "zlib error in tile {sector}");
            let mut d = raw[..8].to_vec();
            d.extend(body);
            Some(d)
        }
        c if c & 1 == 1 => quietly(|| cf1::decode_block(raw, table, dbrel, subrel)).ok(),
        _ => None,
    };
    (t, data)
}

pub fn check_geometry(disc: &Disc, b19: &BTreeMap<u32, Vec<u8>>, x0: i32, y0: i32, fail: &mut Fails) {
    let (table, dbrel) = layout_table(disc);
    let sb_subrel = be16(disc.raw(0, 2), 0x22);
    let subrel = calibrate(disc, &table, dbrel, sb_subrel);
    println!("geometry: calibrated subrel {subrel} (superblock +0x22 = {sb_subrel:#x})");
    let rec4 = *table.get(&T_REC_S4).expect("RECORD_SIZE_TABLE has no entry 0x08") as i64;
    let lat0 = (y0 as f64 / K).to_radians();
    let lon0 = (x0 as f64 / K).to_radians();

    // pass 1: the 0x19 records, in the order the Python visits them
    struct Link {
        kx: i16,
        ky: i16,
        tile: u32,
        s4off: usize,
    }
    let mut links: Vec<Link> = Vec::new();
    for p in b19.values() {
        let (off, cnt) = (be16(p, 8) as usize, be16(p, 10) as usize);
        for i in 0..cnt {
            let r = off + 40 * i;
            links.push(Link { kx: bei16(p, r), ky: bei16(p, r + 2), tile: be32(p, r + 4), s4off: be16(p, r + 0x14) as usize });
        }
    }
    // pass 2: group by tile so every tile is decoded once and nothing is cached
    let mut by_tile: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for (i, l) in links.iter().enumerate() {
        if l.tile != 0 {
            by_tile.entry(l.tile).or_default().push(i);
        }
    }
    let mut res: Vec<Rec> = links.iter().map(|_| Rec::NoTile).collect();
    for (tile, idxs) in &by_tile {
        let (t, data) = tile_data(disc, tile >> 8, &table, dbrel, subrel);
        let usable = match &data {
            Some(d) if t == 0x00 && !d.is_empty() => Some(d),
            _ => None,
        };
        let Some(d) = usable else {
            for &i in idxs {
                res[i] = Rec::BadTile;
            }
            continue;
        };
        let (fx0, fy0) = tile_frame(d, &table).expect("tile frame could not be resolved");
        let (s4, n4) = sections(d, &table)[4];
        for &i in idxs {
            let l = &links[i];
            let rel = l.s4off as i64 - s4 as i64;
            if rel % rec4 != 0 || !(s4 as i64 <= l.s4off as i64 && (l.s4off as i64) < s4 as i64 + n4 as i64 * rec4) {
                res[i] = Rec::BadS4;
                continue;
            }
            let (a, b) = (be16(d, l.s4off) as usize, be16(d, l.s4off + 2) as usize);
            let (u, v) = (be16(d, a) as i64, be16(d, a + 2) as i64);
            let (u2, v2) = (be16(d, b) as i64, be16(d, b + 2) as i64);
            let lon = ((fx0 as f64 + (((u + u2) << VERTEX_SHIFT) as f64) / 2.0) / K).to_radians();
            let lat = ((fy0 as f64 + (((v + v2) << VERTEX_SHIFT) as f64) / 2.0) / K).to_radians();
            res[i] = Rec::Ok { fx: ((lon - lon0) * lat.cos() / STEP, l.kx as f64), fy: ((lat - lat0) / STEP, l.ky as f64) };
        }
    }

    // replay in record order
    let (mut fx, mut fy, mut no_tile) = (Vec::new(), Vec::new(), 0);
    for r in &res {
        match r {
            Rec::NoTile => no_tile += 1,
            Rec::BadTile => fail.add("0x19 +0x04 not a decodable 0x00 tile", 1),
            Rec::BadS4 => fail.add("0x19 +0x14 not a SECTION_4 record", 1),
            Rec::Ok { fx: x, fy: y } => {
                fx.push(*x);
                fy.push(*y);
            }
        }
    }
    println!("geometry: {} records linked to {} tiles, {no_tile} without tile", fy.len(), by_tile.len());
    for (name, pairs) in [("y", &fy), ("x", &fx)] {
        let (a, b, sd) = fit(pairs);
        println!("  {name}: R = {} m, intercept {b:+.3}, residual sd {sd:.2} steps", thousands(a));
        fail.flag(&format!("geometry {name}: R not ~6371 km"), (a - R_EARTH).abs() > 1000.0);
        fail.flag(&format!("geometry {name}: biased or loose"), b.abs() > 0.25 || sd > 2.5);
        for sign in [-1.0f64, 1.0] {
            let r: Vec<f64> = pairs.iter().filter(|(f, k)| sign * f * a > 1.0 && (k - a * f - b).abs() < 5.0).map(|(f, k)| k - a * f - b).collect();
            let bias = r.iter().sum::<f64>() / r.len() as f64;
            println!("    {name} {}: mean residual {bias:+.3} (n {})", if sign < 0.0 { "<0" } else { ">0" }, r.len());
            fail.flag(&format!("geometry {name}: bias follows sign (truncation)"), bias.abs() > 0.25);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thousands_matches_python() {
        assert_eq!(thousands(6371000.4), "6,371,000");
        assert_eq!(thousands(999.0), "999");
        assert_eq!(thousands(1000.0), "1,000");
        assert_eq!(thousands(-1234567.0), "-1,234,567");
    }

    #[test]
    fn fit_recovers_a_line() {
        let pairs: Vec<(f64, f64)> = (0..300).map(|i| (i as f64, 3.0 * i as f64 + 2.0 + ((i % 3) as f64 - 1.0) * 0.01)).collect();
        let (a, b, sd) = fit(&pairs);
        assert!((a - 3.0).abs() < 1e-3 && (b - 2.0).abs() < 0.05 && sd < 0.02, "{a} {b} {sd}");
    }

    #[test]
    fn fit_trims_an_outlier() {
        let mut pairs: Vec<(f64, f64)> = (0..200).map(|i| (i as f64, 2.0 * i as f64 + ((i % 3) as f64 - 1.0) * 0.1)).collect();
        pairs.push((100.0, 5000.0));
        let (a, _, sd) = fit(&pairs);
        assert!((a - 2.0).abs() < 0.01, "a = {a}");
        assert!(sd < 1.0, "sd = {sd}");
    }

    fn table() -> HashMap<u16, u16> {
        [(T_DESC_BASE, 8), (T_REC_S7, 6)].into_iter().collect()
    }

    #[test]
    fn tile_frame_full_box() {
        let mut d = vec![0u8; 8 + 4 * N_SECTIONS + 16];
        let b = 8 + 4 * N_SECTIONS;
        for (i, v) in [100u32, 200, 300, 300].iter().enumerate() {
            d[b + 4 * i..b + 4 * i + 4].copy_from_slice(&v.to_be_bytes());
        }
        // width 200, height 100: 2:1, a full box
        assert_eq!(tile_frame(&d, &table()), Some((100, 200)));
    }

    #[test]
    fn tile_frame_three_field_form_derives_extent() {
        let mut d = vec![0u8; 8 + 4 * N_SECTIONS + 16];
        let b = 8 + 4 * N_SECTIONS;
        // f0 = y0 = 1000, f1 = east = 5000, f2 = y1 = 1000 + 640 -> span 640; no section 7 records
        for (i, v) in [1000u32, 5000, 1640, 0].iter().enumerate() {
            d[b + 4 * i..b + 4 * i + 4].copy_from_slice(&v.to_be_bytes());
        }
        assert_eq!(tile_frame(&d, &table()), Some((5000 - 640, 1000)));
    }

    #[test]
    fn tile_frame_rejects_non_positive_span() {
        let d = vec![0u8; 8 + 4 * N_SECTIONS + 16];
        assert_eq!(tile_frame(&d, &table()), None);
    }
}
