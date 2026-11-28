//! `discverify subrel`: port of evidence/checks/codec_subrel.py. The Python launched
//! tools/verify/oracle_type00.py as a subprocess for each candidate sub-revision; here the same
//! sampling (CPython `random.Random(1).sample`) and the same structural oracle run in-process.
use crate::cf1;
use crate::disc::{be16, quietly, Disc, Report};
use crate::oracle00;
use crate::pyrandom::PyRandom;
use crate::tmcgeom::{calibrate, layout_table};
use std::collections::BTreeMap;

/// Run the oracle on a seeded sample of CF=1 type 0x00 blocks decoded with `subrel`.
/// Returns (total, passed, failed) and prints the failing checks.
pub fn oracle(disc: &Disc, table: &std::collections::HashMap<u16, u16>, dbrel: u16, subrel: u16, sample: usize, seed: u64) -> (usize, usize, usize) {
    let mut todo: Vec<(u32, u32)> = Vec::new();
    disc.walk_strict(|v, h| {
        if h.btype == 0x00 && h.cf == 1 {
            todo.push((v as u32, h.bid & 0xFF));
        }
    });
    if sample > 0 {
        let mut rng = PyRandom::new(seed);
        let k = sample.min(todo.len());
        todo = rng.sample(&todo, k);
    }
    let (mut total, mut pass, mut fail) = (0, 0, 0);
    let mut per_check: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut example: BTreeMap<&'static str, (u32, i64, String)> = BTreeMap::new();
    for (sector, len) in todo {
        let raw = disc.raw(sector as usize, len as usize);
        let fails = match quietly(|| cf1::decode_traced(raw, table, dbrel, subrel)) {
            Err(()) => vec![("decode", -1i64, "decoder error".to_string())],
            Ok((d, tr)) => oracle00::check(&d, table, Some((&tr, raw)), false),
        };
        total += 1;
        if fails.is_empty() {
            pass += 1;
        } else {
            fail += 1;
        }
        let mut seen = std::collections::BTreeSet::new();
        for f in fails {
            if seen.insert(f.0) {
                *per_check.entry(f.0).or_default() += 1;
                example.entry(f.0).or_insert((sector, f.1, f.2));
            }
        }
    }
    for (name, n) in &per_check {
        let (s, off, det) = &example[name];
        println!("        {name:<9} {n:>6} blocks   e.g. sector {s} byte {off}: {det}");
    }
    (total, pass, fail)
}

pub fn run(path: &str, expect: Option<u16>, sample: usize) -> i32 {
    let disc = match Disc::open(path) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    let mut r = Report::default();
    let (table, dbrel) = layout_table(&disc);
    let sb = be16(disc.raw(0, 2), 0x22);
    let det = calibrate(&disc, &table, dbrel, sb);
    println!("INFO sector unit 512 DB-REL {dbrel} superblock +0x22 = {sb:#x} calibrated {det}");
    r.ok("", true, "sector unit detected");
    r.ok("", (sb < 9) == (det < 9), format!("superblock +0x22 ({sb:#x}) and data calibration ({det}) agree on subrel < 9 / >= 9"));
    if let Some(e) = expect {
        r.ok("", (det < 9) == (e < 9), format!("detected side matches the expected subrel {e}"));
    }
    let (good, other) = if det >= 9 { (9u16, 8u16) } else { (8, 9) };
    let (t, p, f) = oracle(&disc, &table, dbrel, good, sample, 1);
    r.ok("", t > 0 && f == 0, format!("subrel {good}: {p}/{t} sampled CF=1 0x00 blocks pass the oracle"));
    let (t2, _p2, f2) = oracle(&disc, &table, dbrel, other, sample, 1);
    r.ok("", f2 > t2 / 2, format!("subrel {other}: {f2}/{t2} sampled blocks FAIL the oracle"));
    r.summary()
}
