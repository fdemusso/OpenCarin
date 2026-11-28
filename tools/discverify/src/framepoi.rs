//! `discverify frame-poi`: port of evidence/checks/geo_frame_poi.py
//! (coordinate frame from named 0x16 points, 0x06 -> 0x10 POI link).
use crate::disc::{be16, be32, bei32, Disc, Report, WINDOW};
use std::collections::{BTreeMap, BTreeSet, HashMap};

const K: f64 = 2e9 / 360.0;
/// Decoded 0x10 blocks kept at once (each at most 48 KiB), so memory stays bounded.
const CACHE_MAX: usize = 512;

/// Reference city centres by stored (lowercase, Latin-1) name: (lat, lon) in degrees.
pub const REF: [(&str, f64, f64); 24] = [
    ("toulouse", 43.6047, 1.4442), ("bordeaux", 44.8378, -0.5792), ("praha", 50.0755, 14.4378),
    ("amsterdam", 52.3676, 4.9041), ("zaragoza", 41.6488, -0.8891), ("helsinki", 60.1699, 24.9384),
    ("k\u{f6}ln", 50.9375, 6.9603), ("wien", 48.2082, 16.3738), ("madrid", 40.4168, -3.7038),
    ("lisboa", 38.7223, -9.1393), ("roma", 41.9028, 12.4964), ("paris", 48.8566, 2.3522),
    ("m\u{fc}nchen", 48.1351, 11.5820), ("oslo", 59.9139, 10.7522), ("stockholm", 59.3293, 18.0686),
    ("k\u{f8}benhavn", 55.6761, 12.5683), ("bruxelles", 50.8503, 4.3517), ("warszawa", 52.2297, 21.0122),
    ("dublin", 53.3498, -6.2603), ("edinburgh", 55.9533, -3.1883), ("g\u{f6}teborg", 57.7089, 11.9746),
    ("hamburg", 53.5511, 9.9937), ("berlin", 52.5200, 13.4050), ("budapest", 47.4979, 19.0402),
];

pub fn hav(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let (p1, p2) = (lat1.to_radians(), lat2.to_radians());
    let dl = (lon2 - lon1).to_radians();
    let h = ((p2 - p1) / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    2.0 * 6371.0 * h.sqrt().asin()
}

/// A named point record of a 0x16 block: returns the name if the pointer looks like a name that
/// is a reference city (the Python condition: first byte an ASCII letter or >= 0x80, NUL-terminated).
pub fn named_ref<'a>(d: &[u8], np: usize) -> Option<&'a str> {
    if !(0 < np && np < d.len()) {
        return None;
    }
    let c = d[np];
    if !(c.is_ascii_alphabetic() || c >= 0x80) {
        return None;
    }
    let end = np + d[np..].iter().position(|&b| b == 0)?;
    let name: String = d[np..end].iter().map(|&b| b as char).collect();
    REF.iter().find(|r| r.0 == name).map(|r| r.0)
}

fn outside(disc: &Disc, bid: u32) -> bool {
    let v = (bid >> 8) as usize;
    v / WINDOW >= 2 || v % WINDOW >= disc.nsec(v / WINDOW)
}

pub fn run(path: &str, max_poi_blocks: usize) -> i32 {
    let disc = match Disc::open(path) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    let mut r = Report::default();
    let cd = crate::profile::cd_id(&disc);
    let px = cd.as_deref().and_then(crate::profile::poi_for);
    if max_poi_blocks == 0 {
        r.ok("P", px.is_some(), format!("an expected-value profile exists for CD-ID {}", cd.as_deref().unwrap_or("?")));
    }
    let px = px.unwrap_or(&crate::profile::POI_21708);

    let mut found: Vec<(&'static str, Vec<(i32, i32)>)> = Vec::new();
    let mut poi_blocks: Vec<u32> = Vec::new();
    let mut n16 = 0usize;
    disc.walk_loose(|_, h| {
        if h.btype == 0x16 && (h.cf == 0 || h.cf == 2) {
            n16 += 1;
            let (_, _, d) = disc.decode(h.bid);
            let d = d.unwrap();
            let (off, cnt) = (be16(&d, 12) as usize, be16(&d, 14) as usize);
            for i in 0..cnt {
                let o = off + 20 * i;
                if o + 20 > d.len() {
                    break;
                }
                let np = be16(&d, o) as usize;
                if let Some(name) = named_ref(&d, np) {
                    let pt = (bei32(&d, o + 8), bei32(&d, o + 12));
                    match found.iter_mut().find(|f| f.0 == name) {
                        Some(f) => f.1.push(pt),
                        None => found.push((name, vec![pt])),
                    }
                }
            }
        } else if h.btype == 0x06 && (h.cf == 0 || h.cf == 2) {
            poi_blocks.push(h.bid);
        }
    });
    println!("INFO plain 0x16 blocks scanned: {n16} ; plain 0x06 blocks: {}", poi_blocks.len());

    let (mut errs, mut errs0) = (Vec::new(), Vec::new());
    for (name, pts) in &found {
        let &(_, lat0, lon0) = REF.iter().find(|r| r.0 == *name).unwrap();
        let mut best: Option<(f64, i32, i32)> = None;
        for &(x, y) in pts {
            let (lon, lat) = (x as f64 / K - 30.0, y as f64 / K);
            let e = hav(lat0, lon0, lat, lon);
            if best.is_none_or(|b| e < b.0) {
                best = Some((e, x, y));
            }
        }
        let (e, x, y) = best.unwrap();
        errs.push(e);
        errs0.push(hav(lat0, lon0, y as f64 / K, x as f64 / K));
        println!("INFO {:<12} err {:6.2} km  (with lon origin 0: {:7.0} km)", name, e, errs0.last().unwrap());
    }
    r.ok("", errs.len() >= 8, format!("{} reference cities found as named 0x16 points", errs.len()));
    let maxe = errs.iter().cloned().fold(f64::MIN, f64::max);
    r.ok("", errs.iter().all(|e| *e < 5.0), format!("every found city within 5 km of its centre (max {maxe:.2} km)"));
    let rms = (errs.iter().map(|e| e * e).sum::<f64>() / errs.len() as f64).sqrt();
    r.ok("", rms < 3.0, format!("rms {rms:.2} km < 3 km"));
    r.ok("", errs0.iter().all(|e| *e > 100.0), "with the origin at lon 0 every city is more than 100 km off");

    // ---- 0x06
    let (mut bad_pos, mut bad_sort, mut nrec, mut bad_link) = (0u64, 0u64, 0u64, 0u64);
    let mut used_cats: BTreeSet<u16> = BTreeSet::new();
    let mut bysize: BTreeMap<i64, u16> = BTreeMap::new();
    let mut sides: BTreeMap<i64, i64> = BTreeMap::new();
    let mut nblk = 0usize;
    let mut null_links = 0u64;
    let mut link_kinds: BTreeMap<String, u64> = BTreeMap::new();
    let mut cache: HashMap<u32, Option<(u16, Vec<u8>)>> = HashMap::new();
    for &bid in &poi_blocks {
        if max_poi_blocks > 0 && nblk >= max_poi_blocks {
            break;
        }
        nblk += 1;
        let (_, _, d) = disc.decode(bid);
        let d = d.unwrap();
        let (off, cnt) = (be16(&d, 8) as usize, be16(&d, 10) as usize);
        let (x0, y0, x1, _y1) = (bei32(&d, 0x10) as i64, bei32(&d, 0x14) as i64, bei32(&d, 0x18) as i64, bei32(&d, 0x1C) as i64);
        let mut mx = 0u16;
        let mut prev: i32 = -1;
        for i in 0..cnt {
            let o = off + 28 * i;
            let (b10, so, lx, ly, cat, poi_id) = (be32(&d, o), be16(&d, o + 4) as usize, be16(&d, o + 6), be16(&d, o + 8), be16(&d, o + 10), be32(&d, o + 16));
            nrec += 1;
            used_cats.insert(cat);
            if (lx as i32) < prev {
                bad_sort += 1;
            }
            prev = lx as i32;
            mx = mx.max(lx);
            if cache.len() >= CACHE_MAX && !cache.contains_key(&b10) {
                cache.clear();
            }
            if b10 == 0 {
                null_links += 1;
                continue;
            }
            let entry = cache.entry(b10).or_insert_with(|| {
                let (t, _, d10) = disc.decode(b10);
                d10.map(|v| (t, v))
            });
            match entry {
                Some((0x10, d10)) => {
                    let det = be16(d10, so + 6) as usize;
                    let (x, y) = (bei32(d10, det) as i64, bei32(d10, det + 4) as i64);
                    let pid = be32(d10, det + 0x1C);
                    if (x, y) != (x0 + lx as i64 * 64, y0 + ly as i64 * 64) || pid != poi_id {
                        bad_pos += 1;
                    }
                }
                other => {
                    bad_link += 1;
                    let k = match other {
                        None if outside(&disc, b10) => "outside the file".to_string(),
                        None => {
                            let h = crate::disc::Hdr::parse(disc.raw((b10 >> 8) as usize, 1));
                            format!("header there: BLOCK_ID {} type {:#x} CF {}", if h.bid == b10 { "matches" } else { "does not match" }, h.btype, h.cf)
                        }
                        Some((t, _)) => format!("block of type {t:#x}"),
                    };
                    *link_kinds.entry(k).or_insert(0u64) += 1;
                }
            }
        }
        let w = x1 - x0;
        let e = bysize.entry(w).or_insert(0);
        *e = (*e).max(mx);
        sides.insert(w, w.div_euclid(64) - 1);
        if mx as i64 > w.div_euclid(64) - 1 {
            bad_pos += 1;
        }
    }
    println!("INFO 0x06: blocks {nblk} records {nrec}");
    println!("INFO 0x06 links not to a plain 0x10 block: {link_kinds:?}");
    for (w, m) in &bysize {
        println!("INFO tile width {:9}: max(LOCAL_X) {:6}  width/64-1 {:6}", w, m, sides[w]);
    }
    r.ok("", nrec > 0, format!("{nrec} 0x06 records read"));
    if max_poi_blocks == 0 {
        r.ok("", nrec == px.records && nblk == px.blocks, format!("{} POI records in {} 0x06 blocks (got {nrec} in {nblk})", px.records, px.blocks));
        r.ok("", null_links == px.null_links, format!("{} 0x06 records have a null (0) link to the 0x10 block (got {null_links})", px.null_links));
        let (_, _, d07) = disc.decode(0x304);
        let d07 = d07.unwrap();
        let listed: BTreeSet<u16> = (0..40).map(|i| be16(&d07, 0x174 + 6 * i)).collect();
        let mut msg = format!("0x07 SECTION_0 category list ({} codes) equals the categories used by the 0x06 records, except {:?} (used, not listed)", listed.len(), px.unlisted_used);
        let want_used: BTreeSet<u16> = listed.iter().copied().chain(px.unlisted_used.iter().copied()).collect();
        if want_used != used_cats {
            msg += &format!(
                "; only listed: {:?}, only used: {:?}",
                listed.difference(&used_cats).collect::<Vec<_>>(),
                used_cats.difference(&listed).collect::<Vec<_>>()
            );
        }
        r.ok("", want_used == used_cats, msg);
    }
    r.ok(
        "",
        bad_link == 0,
        if bad_link == 0 { "every non-null 0x06 record points at a plain 0x10 block".to_string() } else { format!("{bad_link} records point elsewhere or at a packed block") },
    );
    r.ok("", bad_pos == 0, "0x06 position X_min + LOCAL_X*64 == 0x10 detail X/Y (and POI_ID equal) for every record; LOCAL_X <= width/64-1");
    r.ok("", bad_sort == 0, "0x06 records sorted by LOCAL_X");
    r.summary()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn haversine_known_distance() {
        // Paris to Berlin is about 878 km
        let d = hav(48.8566, 2.3522, 52.52, 13.405);
        assert!((d - 878.0).abs() < 5.0, "{d}");
        assert_eq!(hav(10.0, 10.0, 10.0, 10.0), 0.0);
    }

    #[test]
    fn named_ref_accepts_latin1_and_rejects_others() {
        let mut d = vec![0u8; 4];
        d.extend_from_slice(b"k\xf6ln\0");
        d.extend_from_slice(b"nowhere\0");
        d.extend_from_slice(b"\x01paris\0");
        assert_eq!(named_ref(&d, 4), Some("k\u{f6}ln"));
        assert_eq!(named_ref(&d, 9), None);
        assert_eq!(named_ref(&d, 17), None); // first byte 0x01 is neither a letter nor >= 0x80
        assert_eq!(named_ref(&d, 0), None);
        assert_eq!(named_ref(&d, 999), None);
    }

    #[test]
    fn unterminated_name_is_skipped() {
        assert_eq!(named_ref(b"xxparis", 2), None);
    }
}
