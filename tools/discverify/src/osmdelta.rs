//! `discverify osm-stats` / `osm-delta`: what an OpenStreetMap extract holds, and how far the road network of a disc is from it.
//! Read only. Nothing is written to the disc image; the optional outputs are a cache of the OSM polylines and a per-tile CSV.
//!
//! The comparison is by raster, not by way: every polyline (disc segment or OSM way) is sampled every half cell (`--cell`, 20 m by
//! default) and a sample is "matched" when the other set has a sample in the same cell (distance class 0, within about one cell),
//! in the 8 neighbours (class 1, up to about two cells) or in the next ring (class 2, up to about three cells). Class 3 = not
//! matched. A tolerance is part of the result, so the tables show all three. Cells use a fixed local projection (same for both
//! sides), so the metric is consistent but not geodetic.
use crate::countryspace::attribute;
use crate::disc::{be16, quietly, Hdr};
use crate::osmdata::{self, is_drv, Osm, Way, F_NAMED, HW};
use crate::tile00::Tile00;
use crate::tmcgeom::{tile_data, tile_frame_full};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

const KX: f64 = 82_731.0; // metres per degree of longitude at 42 N
const KY: f64 = 110_574.0;
const E7: f64 = 1e-7;

#[derive(Default)]
struct Fx(u64);
impl Hasher for Fx {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, b: &[u8]) {
        for &x in b {
            self.0 = (self.0.rotate_left(5) ^ x as u64).wrapping_mul(0x517c_c1b7_2722_0a95);
        }
    }
    fn write_u64(&mut self, x: u64) {
        self.0 = (self.0.rotate_left(5) ^ x).wrapping_mul(0x517c_c1b7_2722_0a95);
        self.0 ^= self.0 >> 29;
    }
}
type Set = HashSet<u64, BuildHasherDefault<Fx>>;

fn key(ix: i32, iy: i32) -> u64 {
    ((ix as u32 as u64) << 32) | iy as u32 as u64
}

fn xy(p: [i32; 2]) -> (f64, f64) {
    (p[1] as f64 * E7 * KX, p[0] as f64 * E7 * KY)
}

/// Samples of a polyline: (cell x, cell y, metres the sample stands for, x, y in metres).
fn samples(poly: &[[i32; 2]], cell: f64, mut f: impl FnMut(i32, i32, f64, f64, f64)) {
    for w in poly.windows(2) {
        let (a, b) = (xy(w[0]), xy(w[1]));
        let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
        let n = ((len / (cell * 0.5)).ceil() as usize).max(1);
        for i in 0..n {
            let t = (i as f64 + 0.5) / n as f64;
            let (x, y) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
            f((x / cell).floor() as i32, (y / cell).floor() as i32, len / n as f64, x, y);
        }
    }
}

fn near(set: &Set, ix: i32, iy: i32) -> usize {
    if set.contains(&key(ix, iy)) {
        return 0;
    }
    for r in 1..=2i32 {
        for dx in -r..=r {
            for dy in -r..=r {
                if dx.abs().max(dy.abs()) == r && set.contains(&key(ix + dx, iy + dy)) {
                    return r as usize;
                }
            }
        }
    }
    3
}

fn par<T: Send>(n: usize, chunk: usize, jobs: usize, make: impl Fn() -> T + Sync, step: impl Fn(&mut T, std::ops::Range<usize>) + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let out = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..jobs.max(1) {
            s.spawn(|| {
                let mut acc = make();
                loop {
                    let a = next.fetch_add(chunk, Ordering::Relaxed);
                    if a >= n {
                        break;
                    }
                    step(&mut acc, a..(a + chunk).min(n));
                }
                out.lock().unwrap().push(acc);
            });
        }
    });
    out.into_inner().unwrap()
}

fn poly_km(p: &[[i32; 2]]) -> f64 {
    p.windows(2).map(|w| {
        let (a, b) = (xy(w[0]), xy(w[1]));
        ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt()
    }).sum::<f64>() / 1000.0
}

fn load_osm(pbf: &str, cache: Option<&str>, jobs: usize) -> Result<Osm, String> {
    if let Some(c) = cache {
        if std::path::Path::new(c).exists() {
            if let Ok(o) = osmdata::restore(c) {
                eprintln!("INFO osm polylines restored from {c}: {} ways, {} points", o.ways.len(), o.pts.len());
                return Ok(o);
            }
        }
    }
    let o = osmdata::load(pbf, jobs)?;
    if let Some(c) = cache {
        osmdata::save(&o, c).map_err(|e| format!("{c}: {e}"))?;
        // counters next to the cache: they are not part of it
        let txt: String = o.counters.iter().map(|(k, v)| format!("{k}\t{v}\n")).collect();
        let _ = std::fs::write(format!("{c}.counters.tsv"), txt);
    }
    Ok(o)
}

fn counters_of(osm: &Osm, cache: Option<&str>) -> BTreeMap<String, u64> {
    if !osm.counters.is_empty() {
        return osm.counters.clone();
    }
    // restored from the cache: read the counters file written with it
    let mut m = BTreeMap::new();
    if let Some(c) = cache {
        if let Ok(t) = std::fs::read_to_string(format!("{c}.counters.tsv")) {
            for l in t.lines() {
                if let Some((k, v)) = l.split_once('\t') {
                    m.insert(k.to_string(), v.parse().unwrap_or(0));
                }
            }
        }
    }
    m
}

fn print_osm(osm: &Osm, c: &BTreeMap<String, u64>) {
    let get = |k: &str| c.get(k).copied().unwrap_or(0);
    println!("\nOSM EXTRACT");
    if let Some(ts) = osm.replication_ts {
        println!("INFO file replication timestamp {ts} (year {})", osmdata::year_of(ts));
    }
    if let Some(b) = osm.bbox {
        println!("INFO header bbox lon {:.3}..{:.3} lat {:.3}..{:.3}", b.0, b.2, b.1, b.3);
    }
    println!("INFO nodes {} (tagged {}), way nodes without coordinates {}, ways {}, relations {}", get("nodes.all"), get("nodes.tagged"), get("nodes.needed_missing"), get("ways.all"), get("rel.all"));
    let mut km = [0f64; HW.len()];
    let mut segs = [(0u64, 0u64); HW.len()];
    let mut named = [0u64; HW.len()];
    let mut n = [0u64; HW.len()];
    for w in &osm.ways {
        let h = w.hw as usize;
        km[h] += poly_km(osm.poly(w));
        segs[h].0 += w.segs_drv as u64;
        segs[h].1 += w.segs_drvt as u64;
        named[h] += (w.flags & F_NAMED != 0) as u64;
        n[h] += 1;
    }
    println!("\nHIGHWAY WAYS BY VALUE (km from the polyline, named = name or ref tag, segments = how many pieces the disc would cut them into)");
    println!("  {:<14} {:>9} {:>10} {:>7} {:>10}", "highway", "ways", "km", "named", "segments");
    let (mut tk, mut ts, mut tn) = (0.0, 0u64, 0u64);
    for h in 0..HW.len() {
        if n[h] == 0 {
            continue;
        }
        println!("  {:<14} {:>9} {:>10.0} {:>6.0}% {:>10}", HW[h], n[h], km[h], 100.0 * named[h] as f64 / n[h] as f64, if is_drv(h as u8) { segs[h].0 } else { 0 });
        if is_drv(h as u8) {
            tk += km[h];
            ts += segs[h].0;
            tn += n[h];
        }
    }
    println!("INFO drivable (motorway..road, no track): {tn} ways, {tk:.0} km, {ts} segments; with tracks {} segments", segs.iter().enumerate().filter(|(h, _)| *h <= 15).map(|(_, s)| s.1).sum::<u64>());
    println!("\nYEAR OF THE LAST EDIT OF A DRIVABLE WAY (count of ways, then share)");
    let mut years: BTreeMap<i64, u64> = BTreeMap::new();
    for w in &osm.ways {
        if is_drv(w.hw) {
            *years.entry(if w.ts == 0 { 0 } else { osmdata::year_of(w.ts as i64) }).or_default() += 1;
        }
    }
    let tot: u64 = years.values().sum();
    let mut cum = 0;
    for (y, v) in &years {
        cum += v;
        println!("  {y}: {v:>9} ways {:>5.1}%  cumulative {:>5.1}%", 100.0 * *v as f64 / tot as f64, 100.0 * cum as f64 / tot as f64);
    }
    println!("\nCOUNTERS (addresses, places, POIs, relations)");
    for k in ["node.addr_housenumber", "ways.addr_housenumber", "ways.building", "node.poi", "rel.restriction", "rel.boundary", "rel.route", "rel.multipolygon", "ways.highway_area"] {
        println!("  {k:<28} {}", get(k));
    }
    for (k, v) in c {
        if k.starts_with("node.place=") || k.starts_with("rel.restriction.restriction=") || k.starts_with("rel.boundary.admin_level=") {
            println!("  {k:<46} {v}");
        }
    }
    let mut poi: Vec<(&String, &u64)> = c.iter().filter(|(k, _)| k.starts_with("node.poi.") && !k.contains("year")).collect();
    poi.sort_by_key(|x| std::cmp::Reverse(*x.1));
    println!("  top POI node tags:");
    for (k, v) in poi.iter().take(30) {
        println!("    {k:<44} {v}");
    }
}

pub fn run_stats(pbf: &str, cache: Option<&str>, jobs: usize) -> i32 {
    match load_osm(pbf, cache, jobs) {
        Ok(o) => {
            let c = counters_of(&o, cache);
            print_osm(&o, &c);
            0
        }
        Err(e) => {
            eprintln!("{e}");
            2
        }
    }
}

struct DTile {
    sector: u32,
    /// lat0, lon0, lat1, lon1 in 1e-7 degrees
    bb: [i32; 4],
    mask: u64,
    nsec: u32,
    cf: u8,
    dec_len: u32,
    z9_sec: u32,
    segs: u32,
    km: f64,
}

struct DSeg {
    tile: u32,
    class: u8,
    off: u32,
    n: u16,
}

#[derive(Default)]
struct Discs {
    tiles: Vec<DTile>,
    segs: Vec<DSeg>,
    pts: Vec<[i32; 2]>,
    parse_fail: u64,
    no_frame: u64,
    undecoded: u64,
}

pub fn run_delta(iso: &str, pbf: &str, cache: Option<&str>, keep: &str, cell: f64, csv: Option<&str>, jobs: usize) -> i32 {
    let t0 = std::time::Instant::now();
    let disc = match crate::disc::Disc::open(iso) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    let osm = match load_osm(pbf, cache, jobs) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    let counters = counters_of(&osm, cache);
    print_osm(&osm, &counters);

    // ---------------------------------------------------------------- disc side
    let at = attribute(&disc, jobs);
    let Some(ci) = at.countries.iter().position(|c| c.iso == keep.to_lowercase()) else {
        eprintln!("unknown country {keep}");
        return 2;
    };
    let bit = 1u64 << ci;
    let bbox = osm.bbox.unwrap_or((6.4, 35.3, 18.9, 47.3));
    let (blat0, blon0, blat1, blon1) = (((bbox.1 - 0.05) / E7) as i32, ((bbox.0 - 0.05) / E7) as i32, ((bbox.3 + 0.05) / E7) as i32, ((bbox.2 + 0.05) / E7) as i32);
    let t00: Vec<u32> = {
        let mut v: Vec<u32> = at.cx.blocks.iter().filter(|(_, b)| b.1 == 0x00).map(|(s, _)| *s).collect();
        v.sort_unstable();
        v
    };
    println!("\nDISC {keep}: {} street tiles (0x00) on the disc; the ones inside the extract's box are decoded", t00.len());
    let (table, dbrel, subrel) = (&at.cx.table, at.cx.dbrel, at.cx.subrel);
    let parts = par(t00.len(), 64, jobs, Discs::default, |acc, range| {
        for &s in &t00[range] {
            let (len, _) = at.cx.blocks[&s];
            let Some(d) = quietly(|| tile_data(&disc, s, table, dbrel, subrel).1).ok().flatten() else {
                acc.undecoded += 1;
                continue;
            };
            let Some((x, y, w, h)) = quietly(|| tile_frame_full(&d, table)).ok().flatten() else {
                acc.no_frame += 1;
                continue;
            };
            let k = 2_000_000_000.0 / 360.0;
            let (lon0, lon1, lat0, lat1) = (x as f64 / k - 30.0, (x + w) as f64 / k - 30.0, y as f64 / k, (y + h) as f64 / k);
            let bb = [(lat0 / E7) as i32, (lon0 / E7) as i32, (lat1 / E7) as i32, (lon1 / E7) as i32];
            if bb[2] < blat0 || bb[0] > blat1 || bb[3] < blon0 || bb[1] > blon1 {
                continue;
            }
            let mask = at.owner.get(&s).copied().or_else(|| at.estimated.get(&s).copied()).unwrap_or(0);
            let raw = disc.raw(s as usize, len as usize);
            let z9_sec = if mask & bit != 0 && d.len() > 8 {
                use flate2::write::ZlibEncoder;
                use std::io::Write;
                let mut e = ZlibEncoder::new(Vec::new(), flate2::Compression::new(9));
                let _ = e.write_all(&d[8..]);
                ((8 + e.finish().map(|v| v.len()).unwrap_or(0)).div_ceil(512)) as u32
            } else {
                0
            };
            let ti = acc.tiles.len() as u32;
            let mut tile = DTile { sector: s, bb, mask, nsec: len as u32, cf: Hdr::parse(raw).cf, dec_len: d.len() as u32, z9_sec, segs: 0, km: 0.0 };
            match quietly(|| Tile00::parse(&d, table)) {
                Ok(Ok(t)) if t.frame.is_some() => {
                    for sg in &t.segs {
                        let Ok(line) = quietly(|| t.polyline(sg)) else { continue };
                        let off = acc.pts.len() as u32;
                        acc.pts.extend(line.iter().map(|&(lon, lat)| [(lat / E7) as i32, (lon / E7) as i32]));
                        let n = line.len().min(u16::MAX as usize) as u16;
                        tile.km += poly_km(&acc.pts[off as usize..off as usize + n as usize]);
                        acc.segs.push(DSeg { tile: ti, class: sg.raw.get(0x10).copied().unwrap_or(0) & 0x0F, off, n });
                        tile.segs += 1;
                    }
                }
                _ => acc.parse_fail += 1,
            }
            acc.tiles.push(tile);
        }
    });
    // merge, renumbering the tile index of each part
    let mut dd = Discs::default();
    for mut p in parts {
        let (tbase, pbase) = (dd.tiles.len() as u32, dd.pts.len() as u32);
        for s in &mut p.segs {
            s.tile += tbase;
            s.off += pbase;
        }
        dd.tiles.append(&mut p.tiles);
        dd.segs.append(&mut p.segs);
        dd.pts.append(&mut p.pts);
        dd.parse_fail += p.parse_fail;
        dd.no_frame += p.no_frame;
        dd.undecoded += p.undecoded;
    }
    let it_tiles: Vec<usize> = (0..dd.tiles.len()).filter(|&i| dd.tiles[i].mask & bit != 0).collect();
    println!(
        "INFO {} tiles inside the box ({} owned by {keep}, {} of those only by {keep}), {} segments, {} tiles without frame, {} not decoded, {} not parsed, {:.0} s",
        dd.tiles.len(),
        it_tiles.len(),
        it_tiles.iter().filter(|&&i| dd.tiles[i].mask == bit).count(),
        dd.segs.len(),
        dd.no_frame,
        dd.undecoded,
        dd.parse_fail,
        t0.elapsed().as_secs_f64()
    );

    // ---------------------------------------------------------------- size of what is there now
    println!("\nSIZE OF THE {} STREET TILES OF {keep} (0x00; sectors of 512 bytes; z9 = the decoded tile deflated at level 9, i.e. as CF=2)", it_tiles.len());
    let (mut cur, mut cf0, mut cf2, mut segs_n, mut km_n, mut maxsec, mut maxz9) = (0u64, 0u64, 0u64, 0u64, 0f64, 0u32, 0u32);
    let mut by_cf: BTreeMap<u8, (u64, u64)> = BTreeMap::new();
    let mut over255 = 0;
    for &i in &it_tiles {
        let t = &dd.tiles[i];
        cur += t.nsec as u64;
        cf0 += (t.dec_len as u64).div_ceil(512);
        cf2 += t.z9_sec as u64;
        segs_n += t.segs as u64;
        km_n += t.km;
        maxsec = maxsec.max(t.nsec);
        maxz9 = maxz9.max(t.z9_sec);
        over255 += ((t.dec_len as u64).div_ceil(512) > 255) as u32;
        let e = by_cf.entry(t.cf).or_default();
        e.0 += 1;
        e.1 += t.nsec as u64;
    }
    let m = |s: u64| s as f64 * 512.0 / 1048576.0;
    println!("  now (as on the disc):   {cur:>9} sectors {:>8.1} MiB; by CF flag {:?}", m(cur), by_cf.iter().map(|(c, (n, s))| format!("CF={c}: {n} tiles {:.1} MiB", m(*s))).collect::<Vec<_>>());
    println!("  all plain (CF=0):       {cf0:>9} sectors {:>8.1} MiB; largest tile now {maxsec} sectors; tiles over 255 sectors when plain: {over255}", m(cf0));
    println!("  all zlib (CF=2, z9):    {cf2:>9} sectors {:>8.1} MiB; largest {maxz9} sectors", m(cf2));
    println!("  segments {segs_n}, {km_n:.0} km; sectors per 1,000 segments now {:.1}, plain {:.1}, zlib {:.1}", cur as f64 * 1000.0 / segs_n as f64, cf0 as f64 * 1000.0 / segs_n as f64, cf2 as f64 * 1000.0 / segs_n as f64);
    let mut cls = [(0u64, 0f64); 8];
    for s in &dd.segs {
        if dd.tiles[s.tile as usize].mask & bit != 0 {
            let c = &mut cls[(s.class as usize).min(7)];
            c.0 += 1;
            c.1 += poly_km(&dd.pts[s.off as usize..s.off as usize + s.n as usize]);
        }
    }

    // ---------------------------------------------------------------- the two raster sets
    let mut disc_set: Set = Set::default();
    let mut osm_set: Set = Set::default();
    {
        let parts = par(dd.segs.len(), 4096, jobs, Vec::<u64>::new, |v, r| {
            for s in &dd.segs[r] {
                samples(&dd.pts[s.off as usize..s.off as usize + s.n as usize], cell, |ix, iy, _, _, _| v.push(key(ix, iy)));
            }
        });
        for p in parts {
            disc_set.extend(p);
        }
        let parts = par(osm.ways.len(), 4096, jobs, Vec::<u64>::new, |v, r| {
            for w in &osm.ways[r] {
                samples(osm.poly(w), cell, |ix, iy, _, _, _| v.push(key(ix, iy)));
            }
        });
        for p in parts {
            osm_set.extend(p);
        }
    }
    println!("\nINFO raster cells of {cell} m: disc {} cells, OSM (every highway value) {} cells, {:.0} s", disc_set.len(), osm_set.len(), t0.elapsed().as_secs_f64());

    // tile lookup grid (0.05 degrees)
    const G: f64 = 0.05;
    let gk = |lat: i32, lon: i32| (((lat as f64 * E7) / G).floor() as i32, ((lon as f64 * E7) / G).floor() as i32);
    let mut grid: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
    for (i, t) in dd.tiles.iter().enumerate() {
        let (a, b) = (gk(t.bb[0], t.bb[1]), gk(t.bb[2], t.bb[3]));
        for gy in a.0..=b.0 {
            for gx in a.1..=b.1 {
                grid.entry((gy, gx)).or_default().push(i as u32);
            }
        }
    }
    let tile_at = |lat: i32, lon: i32| -> Option<u32> {
        grid.get(&gk(lat, lon))?.iter().copied().find(|&i| {
            let b = &dd.tiles[i as usize].bb;
            lat >= b[0] && lat < b[2] && lon >= b[1] && lon < b[3]
        })
    };

    // ---------------------------------------------------------------- disc against OSM, by class
    println!("\nDISC SEGMENTS OF {keep} AGAINST ANY OSM HIGHWAY (km; matched within 1 / 2 / 3 cells = about {:.0} / {:.0} / {:.0} m)", cell, cell * 2.0, cell * 3.0);
    struct DAcc {
        cls: [[f64; 4]; 8],
        tile_unmatched: Vec<f32>,
    }
    let ntiles = dd.tiles.len();
    let its: Vec<usize> = (0..dd.segs.len()).filter(|&i| dd.tiles[dd.segs[i].tile as usize].mask & bit != 0).collect();
    let parts = par(its.len(), 2048, jobs, || DAcc { cls: [[0.0; 4]; 8], tile_unmatched: vec![0.0; ntiles] }, |a, r| {
        for &si in &its[r] {
            let s = &dd.segs[si];
            samples(&dd.pts[s.off as usize..s.off as usize + s.n as usize], cell, |ix, iy, l, _, _| {
                let d = near(&osm_set, ix, iy);
                a.cls[(s.class as usize).min(7)][d] += l / 1000.0;
                if d == 3 {
                    a.tile_unmatched[s.tile as usize] += (l / 1000.0) as f32;
                }
            });
        }
    });
    let mut cls_cov = [[0f64; 4]; 8];
    let mut tile_unmatched = vec![0f32; ntiles];
    for p in parts {
        for c in 0..8 {
            for d in 0..4 {
                cls_cov[c][d] += p.cls[c][d];
            }
        }
        for (a, b) in tile_unmatched.iter_mut().zip(p.tile_unmatched) {
            *a += b;
        }
    }
    println!("  {:<6} {:>9} {:>10}   {:>8} {:>8} {:>8}", "class", "segments", "km", "<=1 cell", "<=2", "<=3");
    let mut tot = [0f64; 4];
    for c in 0..8 {
        let km: f64 = cls_cov[c].iter().sum();
        if km == 0.0 {
            continue;
        }
        let cum = |k: usize| 100.0 * cls_cov[c][..=k].iter().sum::<f64>() / km;
        println!("  {c:<6} {:>9} {:>10.0}   {:>7.1}% {:>7.1}% {:>7.1}%", cls[c].0, km, cum(0), cum(1), cum(2));
        for d in 0..4 {
            tot[d] += cls_cov[c][d];
        }
    }
    let tk: f64 = tot.iter().sum();
    println!("  {:<6} {:>9} {:>10.0}   {:>7.1}% {:>7.1}% {:>7.1}%", "all", cls.iter().map(|c| c.0).sum::<u64>(), tk, 100.0 * tot[0] / tk, 100.0 * (tot[0] + tot[1]) / tk, 100.0 * (tot[0] + tot[1] + tot[2]) / tk);

    // ---------------------------------------------------------------- OSM against disc, by highway value
    println!("\nOSM WAYS AGAINST THE DISC (every disc segment inside the extract's box counts; km; matched within 1 / 2 / 3 cells)");
    struct OAcc {
        hw: Vec<[f64; 4]>,
        tile_new: Vec<f32>,
        tile_new_trk: Vec<f32>,
        outside_tile: [f64; 3],
        other_country: f64,
        recent: [f64; 2],
        new_by_year: BTreeMap<i64, f64>,
        named_new: f64,
        segs_new: f64,
    }
    let ows: Vec<usize> = (0..osm.ways.len()).collect();
    let parts = par(ows.len(), 2048, jobs, || OAcc { hw: vec![[0.0; 4]; HW.len()], tile_new: vec![0.0; ntiles], tile_new_trk: vec![0.0; ntiles], outside_tile: [0.0; 3], other_country: 0.0, recent: [0.0; 2], new_by_year: BTreeMap::new(), named_new: 0.0, segs_new: 0.0 }, |a, r| {
        for &wi in &ows[r] {
            let w: &Way = &osm.ways[wi];
            let year = if w.ts == 0 { 0 } else { osmdata::year_of(w.ts as i64) };
            let mut unmatched_len = 0.0;
            let mut total_len = 0.0;
            samples(osm.poly(w), cell, |ix, iy, l, x, y| {
                let d = near(&disc_set, ix, iy);
                a.hw[w.hw as usize][d] += l / 1000.0;
                total_len += l;
                if d == 3 && (is_drv(w.hw) || w.hw == 15) {
                    unmatched_len += l;
                    let (lat, lon) = ((y / KY / E7) as i32, (x / KX / E7) as i32);
                    match tile_at(lat, lon) {
                        Some(t) if dd.tiles[t as usize].mask & bit != 0 => {
                            if w.hw == 15 {
                                a.tile_new_trk[t as usize] += (l / 1000.0) as f32;
                            } else {
                                a.tile_new[t as usize] += (l / 1000.0) as f32;
                            }
                        }
                        Some(_) => a.other_country += l / 1000.0,
                        None => a.outside_tile[(w.hw == 15) as usize] += l / 1000.0,
                    }
                }
            });
            if is_drv(w.hw) && total_len > 0.0 {
                let share = unmatched_len / total_len;
                *a.new_by_year.entry(year).or_default() += unmatched_len / 1000.0;
                a.segs_new += share * w.segs_drv as f64;
                if w.flags & F_NAMED != 0 {
                    a.named_new += unmatched_len / 1000.0;
                }
                a.recent[(year >= 2020) as usize] += total_len / 1000.0;
            }
        }
    });
    let mut hwc = vec![[0f64; 4]; HW.len()];
    let (mut tile_new, mut tile_new_trk) = (vec![0f32; ntiles], vec![0f32; ntiles]);
    let (mut outside, mut other, mut new_by_year, mut named_new, mut segs_new, mut recent) = ([0f64; 3], 0f64, BTreeMap::<i64, f64>::new(), 0f64, 0f64, [0f64; 2]);
    for p in parts {
        for h in 0..HW.len() {
            for d in 0..4 {
                hwc[h][d] += p.hw[h][d];
            }
        }
        for (a, b) in tile_new.iter_mut().zip(p.tile_new) {
            *a += b;
        }
        for (a, b) in tile_new_trk.iter_mut().zip(p.tile_new_trk) {
            *a += b;
        }
        for i in 0..3 {
            outside[i] += p.outside_tile[i];
        }
        other += p.other_country;
        named_new += p.named_new;
        segs_new += p.segs_new;
        for i in 0..2 {
            recent[i] += p.recent[i];
        }
        for (y, v) in p.new_by_year {
            *new_by_year.entry(y).or_default() += v;
        }
    }
    println!("  {:<14} {:>10}   {:>8} {:>8} {:>8}", "highway", "km", "<=1 cell", "<=2", "<=3");
    for h in 0..HW.len() {
        let km: f64 = hwc[h].iter().sum();
        if km == 0.0 {
            continue;
        }
        let cum = |k: usize| 100.0 * hwc[h][..=k].iter().sum::<f64>() / km;
        println!("  {:<14} {:>10.0}   {:>7.1}% {:>7.1}% {:>7.1}%", HW[h], km, cum(0), cum(1), cum(2));
    }

    // ---------------------------------------------------------------- what is new, what is gone, per tile
    let drv_km: f64 = (0..HW.len()).filter(|&h| is_drv(h as u8)).map(|h| hwc[h].iter().sum::<f64>()).sum();
    let new_total: f64 = tile_new.iter().map(|&v| v as f64).sum::<f64>();
    println!("\nWHAT IS NEW IN OSM (drivable ways, samples not matched within 3 cells; km)");
    println!("  inside tiles of {keep}: {new_total:.0} km; inside tiles of another country only: {other:.0} km; inside no tile of the disc: {:.0} km (drivable), {:.0} km (tracks)", outside[0], outside[1]);
    println!("  drivable OSM km {drv_km:.0}; of them unmatched in {keep} tiles {:.1}%, in no tile {:.1}%", 100.0 * new_total / drv_km, 100.0 * outside[0] / drv_km);
    println!("  unmatched drivable km that are named {named_new:.0}; the disc would cut about {segs_new:.0} new segments from them");
    println!("  km by year of the last edit of the way: drivable ways edited up to 2019 {:.0}, from 2020 {:.0}", recent[0], recent[1]);
    let tot_new: f64 = new_by_year.values().sum();
    let mut c = 0.0;
    print!("  unmatched km by year of last edit (cumulative %):");
    for (y, v) in &new_by_year {
        c += v;
        print!(" {y}:{:.0}%", 100.0 * c / tot_new.max(1.0));
    }
    println!();

    println!("\nPER TILE OF {keep} (only {keep}: tiles reached by no other country; the border tiles are listed apart)");
    let buckets: [f64; 8] = [0.0, 0.01, 0.02, 0.05, 0.10, 0.20, 0.50, 1.0e9];
    for (label, only) in [("tiles owned only by it", true), ("tiles shared with another country", false)] {
        let sel: Vec<usize> = it_tiles.iter().copied().filter(|&i| (dd.tiles[i].mask == bit) == only).collect();
        if sel.is_empty() {
            continue;
        }
        let sectors: u64 = sel.iter().map(|&i| dd.tiles[i].nsec as u64).sum();
        println!("  {label}: {} tiles, {:.1} MiB", sel.len(), m(sectors));
        println!("    (new OSM km + disc km without OSM) as a share of the disc km of the tile, cumulative:");
        let mut row = vec![0usize; buckets.len()];
        let mut sec_row = vec![0u64; buckets.len()];
        for &i in &sel {
            let t = &dd.tiles[i];
            let f = (tile_new[i] as f64 + tile_unmatched[i] as f64) / t.km.max(0.1);
            let b = buckets.iter().position(|&l| f <= l.max(1e-9)).unwrap_or(buckets.len() - 1);
            row[b] += 1;
            sec_row[b] += t.nsec as u64;
        }
        let mut cumn = 0;
        let mut cums = 0;
        for (b, &lim) in buckets.iter().enumerate() {
            cumn += row[b];
            cums += sec_row[b];
            println!("    <= {:>5.0}%   {:>6} tiles ({:>5.1}%)   {:>8.1} MiB cumulative", if lim > 1e8 { 9999.0 } else { lim * 100.0 }, cumn, 100.0 * cumn as f64 / sel.len() as f64, m(cums));
        }
        let (mut nk, mut gk_) = (0f64, 0f64);
        for &i in &sel {
            nk += tile_new[i] as f64;
            gk_ += tile_unmatched[i] as f64;
        }
        println!("    totals: new in OSM {nk:.0} km, disc without OSM {gk_:.0} km, disc total {:.0} km", sel.iter().map(|&i| dd.tiles[i].km).sum::<f64>());
    }

    // ---------------------------------------------------------------- forecast of the size of a regenerated Italy
    println!("\nSIZE FORECAST FOR A TILE SET MADE FROM OSM (drivable ways only; segments as the disc cuts them; per-1000-segment sector figures of the tiles above)");
    let osm_segs: u64 = osm.ways.iter().map(|w| w.segs_drv as u64).sum();
    let osm_segs_t: u64 = osm.ways.iter().map(|w| w.segs_drvt as u64).sum();
    println!("  OSM segments: {osm_segs} without tracks, {osm_segs_t} with; the disc has {segs_n} in {keep} tiles (ratio {:.2} / {:.2})", osm_segs as f64 / segs_n as f64, osm_segs_t as f64 / segs_n as f64);
    for (label, per) in [("as now", cur), ("plain CF=0", cf0), ("zlib CF=2", cf2)] {
        let f = |n: u64| m((per as f64 * n as f64 / segs_n as f64) as u64);
        println!("  {label:<11}: {:>8.1} MiB today -> {:>8.1} MiB for OSM without tracks, {:>8.1} MiB with tracks", m(per), f(osm_segs), f(osm_segs_t));
    }
    let (names0e, houses04, cities0c, sec_by_type) = inventory(&at, bit, &disc);
    println!("\nOTHER BLOCKS OF {keep} ON THE DISC (owner mask contains {keep}; shared ones counted whole)");
    for (t, (n, s, sh)) in &sec_by_type {
        println!("  type {t:#04x}: {n:>7} blocks {:>8.1} MiB (of which shared with another country {:.1} MiB)", m(*s), m(*sh));
    }
    println!("  records in the section 0 of the blocks: 0x0E street names {names0e}, 0x04 house-number records {houses04}, 0x0C city records {cities0c}");
    println!("  OSM for comparison: named drivable ways {}, addr:housenumber nodes {} + ways {}, place nodes {}", osm.ways.iter().filter(|w| is_drv(w.hw) && w.flags & F_NAMED != 0).count(), counters.get("node.addr_housenumber").copied().unwrap_or(0), counters.get("ways.addr_housenumber").copied().unwrap_or(0), counters.iter().filter(|(k, _)| k.starts_with("node.place=")).map(|(_, v)| *v).sum::<u64>());

    if let Some(p) = csv {
        let mut s = String::from("sector,lat0,lon0,lat1,lon1,only_it,sectors,cf,dec_bytes,z9_sectors,segments,km,new_osm_km,disc_unmatched_km,new_track_km\n");
        for &i in &it_tiles {
            let t = &dd.tiles[i];
            s += &format!("{},{},{},{},{},{},{},{},{},{},{},{:.3},{:.3},{:.3},{:.3}\n", t.sector, t.bb[0], t.bb[1], t.bb[2], t.bb[3], (t.mask == bit) as u8, t.nsec, t.cf, t.dec_len, t.z9_sec, t.segs, t.km, tile_new[i], tile_unmatched[i], tile_new_trk[i]);
        }
        let _ = std::fs::write(p, s);
        println!("INFO per-tile table written to {p}");
    }
    println!("INFO done in {:.0} s", t0.elapsed().as_secs_f64());
    0
}

/// Counts of records and sectors by block type for the blocks the country reaches.
fn inventory(at: &crate::countryspace::Attr, bit: u64, disc: &crate::disc::Disc) -> (u64, u64, u64, BTreeMap<u16, (u64, u64, u64)>) {
    let mut by: BTreeMap<u16, (u64, u64, u64)> = BTreeMap::new();
    let (mut n0e, mut n04, mut n0c) = (0u64, 0u64, 0u64);
    let mut keys: Vec<u32> = at.owner.iter().filter(|(_, m)| **m & bit != 0).map(|(s, _)| *s).collect();
    keys.sort_unstable();
    for s in keys {
        let (len, t) = at.cx.blocks[&s];
        let mask = at.owner[&s];
        let e = by.entry(t).or_default();
        e.0 += 1;
        e.1 += len as u64;
        if mask != bit {
            e.2 += len as u64;
        }
        if matches!(t, 0x0E | 0x04 | 0x0C) {
            if let Some(d) = at.cx.dec(((s as u64) << 8 | len as u64) as u32) {
                if d.len() >= 12 {
                    let n = be16(&d, 10) as u64;
                    match t {
                        0x0E => n0e += n,
                        0x04 => n04 += n,
                        _ => n0c += n,
                    }
                }
            }
        }
    }
    let _ = disc;
    (n0e, n04, n0c, by)
}
