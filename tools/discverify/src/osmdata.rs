//! Reads an OpenStreetMap extract (`.osm.pbf`) into what the Italy delta study needs: the `highway` ways with their geometry,
//! how many segments the disc would cut each into, and counters for everything else (addresses, places, POIs, restrictions,
//! years of the last edit). Read only; used by `osm-stats` and `osm-delta`.
//!
//! Two passes over the file: ways and relations first (which node ids are needed, how often each is used), then the nodes
//! (coordinates of the needed ones, tag counters of all). A node used by two or more ways of the same family is a junction, so
//! a way splits into `1 + interior junction nodes` segments, which is how the disc cuts its roads (a segment runs between graph
//! nodes). Two families: `drv` (roads a car can use, no tracks) and `drvt` (the same plus tracks).
use osmpbf::{BlobDecode, BlobReader, PrimitiveBlock};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::sync::Mutex;

/// `highway=` values, in report order; anything else is `other`.
pub const HW: [&str; 27] = [
    "motorway", "motorway_link", "trunk", "trunk_link", "primary", "primary_link", "secondary", "secondary_link", "tertiary",
    "tertiary_link", "unclassified", "residential", "living_street", "service", "road", "track", "pedestrian", "footway", "path",
    "cycleway", "steps", "bridleway", "busway", "construction", "proposed", "corridor", "other",
];

pub fn hw_index(v: &str) -> u8 {
    HW.iter().position(|h| *h == v).unwrap_or(HW.len() - 1) as u8
}

/// A way a car can use (OSM `highway` value index): motorway ... road.
pub fn is_drv(hw: u8) -> bool {
    hw <= 14
}
/// The same plus tracks.
pub fn is_drvt(hw: u8) -> bool {
    hw <= 15
}

pub const F_ONEWAY: u8 = 1;
pub const F_NAMED: u8 = 2;
pub const F_MAXSPEED: u8 = 4;
pub const F_NOACCESS: u8 = 8;
pub const F_ROUNDABOUT: u8 = 16;
pub const F_BRIDGE_TUNNEL: u8 = 32;

#[derive(Clone, Copy, Default)]
pub struct Way {
    pub hw: u8,
    pub flags: u8,
    /// seconds since 1970 of the last edit (0 = the file carries no metadata)
    pub ts: u32,
    /// segments the disc would make of it (junction nodes of the `drv` / `drvt` families)
    pub segs_drv: u16,
    pub segs_drvt: u16,
    pub off: u32,
    pub n: u32,
}

#[derive(Default)]
pub struct Osm {
    pub ways: Vec<Way>,
    /// (lat, lon) in 1e-7 degrees
    pub pts: Vec<[i32; 2]>,
    pub counters: BTreeMap<String, u64>,
    pub replication_ts: Option<i64>,
    pub bbox: Option<(f64, f64, f64, f64)>,
}

impl Osm {
    pub fn poly(&self, w: &Way) -> &[[i32; 2]] {
        &self.pts[w.off as usize..(w.off + w.n) as usize]
    }
}

pub fn year_of(ts_s: i64) -> i64 {
    1970 + ((ts_s as f64) / 31_556_952.0).floor() as i64
}

fn blocks<A: Send>(path: &str, jobs: usize, make: impl Fn() -> A + Sync, step: impl Fn(&mut A, &PrimitiveBlock) + Sync) -> Result<Vec<A>, String> {
    let reader = Mutex::new(BlobReader::from_path(path).map_err(|e| format!("{path}: {e}"))?);
    let out = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..jobs.max(1) {
            s.spawn(|| {
                let mut acc = make();
                loop {
                    let blob = reader.lock().unwrap().next();
                    let Some(Ok(blob)) = blob else { break };
                    if let Ok(BlobDecode::OsmData(b)) = blob.decode() {
                        step(&mut acc, &b);
                    }
                }
                out.lock().unwrap().push(acc);
            });
        }
    });
    Ok(out.into_inner().unwrap())
}

fn add(m: &mut BTreeMap<String, u64>, k: String, n: u64) {
    *m.entry(k).or_default() += n;
}

fn merge(into: &mut BTreeMap<String, u64>, from: BTreeMap<String, u64>) {
    for (k, v) in from {
        *into.entry(k).or_default() += v;
    }
}

/// Keys of a node that make it a point of interest, with the value counted as `node.poi.key=value`.
const POI_KEYS: [&str; 12] = ["amenity", "shop", "tourism", "leisure", "healthcare", "office", "craft", "historic", "railway", "aeroway", "emergency", "man_made"];

struct Pass2 {
    hits: Vec<(u32, i32, i32)>,
    c: BTreeMap<String, u64>,
    nodes: u64,
}

fn node_tags(c: &mut BTreeMap<String, u64>, tags: &[(&str, &str)], ts: Option<i64>) {
    let (mut place, mut addr, mut poi) = (None, false, None);
    for &(k, v) in tags {
        match k {
            "place" => place = Some(v),
            "addr:housenumber" => addr = true,
            k if poi.is_none() && POI_KEYS.contains(&k) => poi = Some(format!("{k}={v}")),
            _ => {}
        }
    }
    let year = ts.map(|m| year_of(m / 1000)).unwrap_or(0);
    add(c, "nodes.tagged".into(), 1);
    if let Some(p) = place {
        add(c, format!("node.place={p}"), 1);
    }
    if addr {
        add(c, "node.addr_housenumber".into(), 1);
        add(c, format!("node.addr_housenumber.year.{year}"), 1);
    }
    if let Some(p) = poi {
        add(c, "node.poi".into(), 1);
        add(c, format!("node.poi.{p}"), 1);
        add(c, format!("node.poi.year.{year}"), 1);
    }
}

struct Pass1 {
    ways: Vec<(Way, Vec<i64>)>,
    c: BTreeMap<String, u64>,
}

pub fn load(path: &str, jobs: usize) -> Result<Osm, String> {
    let mut osm = Osm::default();
    if let Ok(mut r) = BlobReader::from_path(path) {
        if let Some(Ok(b)) = r.next() {
            if let Ok(h) = b.to_headerblock() {
                osm.replication_ts = h.osmosis_replication_timestamp();
                osm.bbox = h.bbox().map(|b| (b.left, b.bottom.min(b.top), b.right, b.top.max(b.bottom)));
            }
        }
    }

    // ---- pass 1: ways and relations
    let t0 = std::time::Instant::now();
    let parts = blocks(
        path,
        jobs,
        || Pass1 { ways: Vec::new(), c: BTreeMap::new() },
        |a, b| {
            for g in b.groups() {
                for w in g.ways() {
                    let ts = w.info().milli_timestamp().map(|m| (m / 1000) as u32).unwrap_or(0);
                    let year = if ts == 0 { 0 } else { year_of(ts as i64) };
                    let (mut hw, mut flags, mut housenumber) = (None, 0u8, false);
                    let (mut building, mut area) = (false, false);
                    for (k, v) in w.tags() {
                        match k {
                            "highway" => hw = Some(hw_index(v)),
                            "oneway" if v == "yes" || v == "-1" => flags |= F_ONEWAY,
                            "name" | "ref" => flags |= F_NAMED,
                            "maxspeed" => flags |= F_MAXSPEED,
                            "access" | "motor_vehicle" | "vehicle" if v == "no" || v == "private" => flags |= F_NOACCESS,
                            "junction" if v == "roundabout" => flags |= F_ROUNDABOUT,
                            "bridge" | "tunnel" if v != "no" => flags |= F_BRIDGE_TUNNEL,
                            "addr:housenumber" => housenumber = true,
                            "building" => building = true,
                            "area" if v == "yes" => area = true,
                            _ => {}
                        }
                    }
                    add(&mut a.c, "ways.all".into(), 1);
                    if housenumber {
                        add(&mut a.c, "ways.addr_housenumber".into(), 1);
                        add(&mut a.c, format!("ways.addr_housenumber.year.{year}"), 1);
                    }
                    if building {
                        add(&mut a.c, "ways.building".into(), 1);
                    }
                    let Some(hw) = hw else { continue };
                    if area && hw >= 16 {
                        add(&mut a.c, "ways.highway_area".into(), 1);
                    }
                    let refs: Vec<i64> = w.refs().collect();
                    add(&mut a.c, format!("hw.{}.ways", HW[hw as usize]), 1);
                    add(&mut a.c, format!("hw.{}.year.{year}", HW[hw as usize]), 1);
                    a.ways.push((Way { hw, flags, ts, ..Default::default() }, refs));
                }
                for r in g.relations() {
                    let mut ty = "";
                    let mut sub = String::new();
                    for (k, v) in r.tags() {
                        match k {
                            "type" => ty = v,
                            "restriction" | "route" | "admin_level" if sub.is_empty() => sub = format!("{k}={v}"),
                            _ => {}
                        }
                    }
                    add(&mut a.c, "rel.all".into(), 1);
                    if ty == "restriction" || ty == "boundary" || ty == "route" || ty == "multipolygon" {
                        add(&mut a.c, format!("rel.{ty}"), 1);
                        if ty == "restriction" {
                            add(&mut a.c, format!("rel.restriction.{sub}"), 1);
                            let ts = r.info().milli_timestamp().map(|m| year_of(m / 1000)).unwrap_or(0);
                            add(&mut a.c, format!("rel.restriction.year.{ts}"), 1);
                        } else if ty == "boundary" && sub.starts_with("admin_level") {
                            add(&mut a.c, format!("rel.boundary.{sub}"), 1);
                        }
                    }
                }
            }
        },
    )?;
    let mut ways: Vec<(Way, Vec<i64>)> = Vec::new();
    for p in parts {
        ways.extend(p.ways);
        merge(&mut osm.counters, p.c);
    }
    eprintln!("INFO osm pass 1: {} highway ways, {:.0} s", ways.len(), t0.elapsed().as_secs_f64());

    // ---- node ids needed, how many times each is used by each family
    let mut needed: Vec<i64> = ways.iter().flat_map(|(_, r)| r.iter().copied()).collect();
    needed.sort_unstable();
    needed.dedup();
    let index = |id: i64| needed.binary_search(&id).expect("node of a way is in the list");
    let mut use_drv = vec![0u8; needed.len()];
    let mut use_drvt = vec![0u8; needed.len()];
    let mut flat: Vec<u32> = Vec::new();
    let mut spans: Vec<(usize, usize)> = Vec::with_capacity(ways.len());
    for (w, refs) in &ways {
        let start = flat.len();
        for &r in refs {
            let i = index(r);
            flat.push(i as u32);
            if is_drv(w.hw) {
                use_drv[i] = use_drv[i].saturating_add(1);
            }
            if is_drvt(w.hw) {
                use_drvt[i] = use_drvt[i].saturating_add(1);
            }
        }
        spans.push((start, flat.len()));
    }
    eprintln!("INFO {} distinct nodes needed, {:.0} s", needed.len(), t0.elapsed().as_secs_f64());

    // ---- pass 2: coordinates of the needed nodes, tag counters of every node
    let needed_ref = &needed;
    let parts = blocks(
        path,
        jobs,
        || Pass2 { hits: Vec::new(), c: BTreeMap::new(), nodes: 0 },
        |a, b| {
            for g in b.groups() {
                for n in g.dense_nodes() {
                    a.nodes += 1;
                    if let Ok(i) = needed_ref.binary_search(&n.id()) {
                        a.hits.push((i as u32, n.decimicro_lat(), n.decimicro_lon()));
                    }
                    let tags: Vec<(&str, &str)> = n.tags().collect();
                    if !tags.is_empty() {
                        let ts = n.info().map(|i| i.milli_timestamp());
                        node_tags(&mut a.c, &tags, ts);
                    }
                }
                for n in g.nodes() {
                    a.nodes += 1;
                    if let Ok(i) = needed_ref.binary_search(&n.id()) {
                        a.hits.push((i as u32, n.decimicro_lat(), n.decimicro_lon()));
                    }
                    let tags: Vec<(&str, &str)> = n.tags().collect();
                    if !tags.is_empty() {
                        node_tags(&mut a.c, &tags, n.info().milli_timestamp());
                    }
                }
            }
        },
    )?;
    let mut coords = vec![[i32::MIN, i32::MIN]; needed.len()];
    let mut nodes = 0u64;
    for p in parts {
        nodes += p.nodes;
        for (i, lat, lon) in p.hits {
            coords[i as usize] = [lat, lon];
        }
        merge(&mut osm.counters, p.c);
    }
    osm.counters.insert("nodes.all".into(), nodes);
    let missing = coords.iter().filter(|c| c[0] == i32::MIN).count();
    osm.counters.insert("nodes.needed_missing".into(), missing as u64);
    eprintln!("INFO osm pass 2: {nodes} nodes, {missing} way nodes without coordinates, {:.0} s", t0.elapsed().as_secs_f64());

    // ---- polylines and segment counts
    for ((mut w, _), (a, b)) in ways.into_iter().zip(spans) {
        let ids = &flat[a..b];
        w.off = osm.pts.len() as u32;
        let mut pts: Vec<[i32; 2]> = ids.iter().map(|&i| coords[i as usize]).filter(|c| c[0] != i32::MIN).collect();
        w.n = pts.len() as u32;
        let segs = |uses: &[u8], on: bool| -> u16 {
            if !on || ids.len() < 2 {
                return 0;
            }
            let interior = ids[1..ids.len() - 1].iter().filter(|&&i| uses[i as usize] >= 2).count();
            (1 + interior).min(u16::MAX as usize) as u16
        };
        w.segs_drv = segs(&use_drv, is_drv(w.hw));
        w.segs_drvt = segs(&use_drvt, is_drvt(w.hw));
        if w.n >= 2 {
            osm.pts.append(&mut pts);
            osm.ways.push(w);
        }
    }
    Ok(osm)
}

const MAGIC: &[u8; 8] = b"OSMWAYS1";

/// Cache of the polylines so that the second run skips the two passes (counters are not cached).
pub fn save(osm: &Osm, path: &str) -> std::io::Result<()> {
    let mut f = std::io::BufWriter::new(std::fs::File::create(path)?);
    f.write_all(MAGIC)?;
    f.write_all(&(osm.ways.len() as u64).to_le_bytes())?;
    f.write_all(&(osm.pts.len() as u64).to_le_bytes())?;
    for w in &osm.ways {
        f.write_all(&[w.hw, w.flags])?;
        for v in [w.ts, w.off, w.n] {
            f.write_all(&v.to_le_bytes())?;
        }
        f.write_all(&w.segs_drv.to_le_bytes())?;
        f.write_all(&w.segs_drvt.to_le_bytes())?;
    }
    for p in &osm.pts {
        f.write_all(&p[0].to_le_bytes())?;
        f.write_all(&p[1].to_le_bytes())?;
    }
    f.flush()
}

pub fn restore(path: &str) -> std::io::Result<Osm> {
    let mut b = Vec::new();
    std::fs::File::open(path)?.read_to_end(&mut b)?;
    if &b[..8] != MAGIC {
        return Err(std::io::Error::other("not an osm way cache"));
    }
    let u64at = |o: usize| u64::from_le_bytes(b[o..o + 8].try_into().unwrap()) as usize;
    let u32at = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
    let i32at = |o: usize| i32::from_le_bytes(b[o..o + 4].try_into().unwrap());
    let (nw, np) = (u64at(8), u64at(16));
    let mut osm = Osm::default();
    let mut o = 24;
    for _ in 0..nw {
        osm.ways.push(Way {
            hw: b[o],
            flags: b[o + 1],
            ts: u32at(o + 2),
            off: u32at(o + 6),
            n: u32at(o + 10),
            segs_drv: u16::from_le_bytes([b[o + 14], b[o + 15]]),
            segs_drvt: u16::from_le_bytes([b[o + 16], b[o + 17]]),
        });
        o += 18;
    }
    for _ in 0..np {
        osm.pts.push([i32at(o), i32at(o + 4)]);
        o += 8;
    }
    Ok(osm)
}
