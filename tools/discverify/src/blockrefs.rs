//! `discverify block-refs`: do the decoded blocks of a type hold BLOCK_IDs? (Needed to know whether rewriting the address of a
//! block means rewriting the CF=1 blocks of that type, which have no encoder: `docs/carindb/11-writer-design.md` section 2.)
//!
//! A hit is a big-endian u32 at any byte offset (the block's own BLOCK_ID at offset 0 excluded) that names a block of the disc: its
//! sector starts a block and its length byte equals that block's length. Chance gives hits too (about 365,339 valid values of
//! 2^32 per position), so the same bytes are also read little-endian as a null model: a type has references when the big-endian count is
//! far above the little-endian one. Positive control: CF=2 blocks of `0x0E`, known to hold `0x00` tile references.
use crate::disc::{quietly, Disc, Hdr};
use crate::layout::{walk_chain, Info};
use crate::tmcgeom::{calibrate, layout_table, tile_data};
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

#[derive(Default, Clone)]
struct Row {
    blocks: u64,
    undecodable: u64,
    bytes: u64,
    hits_be: u64,
    hits_le: u64,
    with_hit_be: u64,
    with_hit_le: u64,
    target_types: BTreeMap<u16, u64>,
    target_types_le: BTreeMap<u16, u64>,
    example: Option<String>,
}

fn scan(d: &[u8], blocks: &HashMap<u32, Info>, row: &mut Row, sector: u32) {
    let (mut be_n, mut le_n) = (0u64, 0u64);
    for p in 4..d.len().saturating_sub(3) {
        let x = u32::from_be_bytes([d[p], d[p + 1], d[p + 2], d[p + 3]]);
        for (v, be) in [(x, true), (x.swap_bytes(), false)] {
            let len = (v & 0xFF) as u8;
            if len == 0 || len > 96 {
                continue;
            }
            if let Some(b) = blocks.get(&(v >> 8)) {
                if b.0 == len {
                    if be {
                        be_n += 1;
                        *row.target_types.entry(b.1).or_default() += 1;
                        if row.example.is_none() {
                            row.example = Some(format!("block {sector:#x} offset {p:#x} -> {v:#010x} (type {:#04x})", b.1));
                        }
                    } else {
                        le_n += 1;
                        *row.target_types_le.entry(b.1).or_default() += 1;
                    }
                }
            }
        }
    }
    row.hits_be += be_n;
    row.hits_le += le_n;
    row.with_hit_be += (be_n > 0) as u64;
    row.with_hit_le += (le_n > 0) as u64;
    row.bytes += d.len() as u64;
}

/// Types the rule below ignores as targets: small system blocks whose BLOCK_ID reads like a small integer (0x00000304 for `0x07`, 0x00000002 for the root).
const SYSTEM: [u16; 5] = [0x07, 0x0A, 0x0B, 0x12, 0x13];

/// `yes`: the big-endian hits on data blocks are at least 20 times the little-endian ones and number 1,000 or more.
/// `no`: they are at most 3 times the little-endian ones plus 10.
fn holds_refs(r: &Row) -> (u64, u64) {
    let sum = |m: &BTreeMap<u16, u64>| m.iter().filter(|(t, _)| !SYSTEM.contains(t)).map(|(_, n)| *n).sum::<u64>();
    (sum(&r.target_types), sum(&r.target_types_le))
}

pub fn run(path: &str, types: &[u16], cfs: &[u8], sample: usize, jobs: usize, expect: &[(u16, bool)]) -> i32 {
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
        walk_chain(disc.img.read(f, 0, f.size as usize), idx, &mut blocks);
    }
    let (table, dbrel) = layout_table(&disc);
    let subrel = calibrate(&disc, &table, dbrel, crate::disc::be16(disc.raw(0, 2), 0x22));
    // blocks to scan, per (type, cf), evenly spread when sampled
    let mut groups: BTreeMap<(u16, u8), Vec<u32>> = BTreeMap::new();
    let mut all: Vec<(&u32, &Info)> = blocks.iter().collect();
    all.sort_unstable_by_key(|b| *b.0);
    for (s, b) in all {
        if types.contains(&b.1) && cfs.contains(&b.2) {
            groups.entry((b.1, b.2)).or_default().push(*s);
        }
    }
    let mut todo: Vec<(u32, (u16, u8))> = Vec::new();
    for (k, v) in &groups {
        let n = if sample == 0 { v.len() } else { sample.min(v.len()) };
        for i in 0..n {
            todo.push((v[i * v.len() / n], *k));
        }
    }
    println!("INFO {} blocks to scan, subrel {subrel}, DB-REL {dbrel}, {jobs} threads", todo.len());
    let next = AtomicUsize::new(0);
    let rows: Mutex<BTreeMap<(u16, u8), Row>> = Mutex::new(BTreeMap::new());
    std::thread::scope(|s| {
        for _ in 0..jobs.max(1) {
            s.spawn(|| {
                let mut local: BTreeMap<(u16, u8), Row> = BTreeMap::new();
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(&(sector, key)) = todo.get(i) else { break };
                    let row = local.entry(key).or_default();
                    row.blocks += 1;
                    match quietly(|| tile_data(&disc, sector, &table, dbrel, subrel).1) {
                        Ok(Some(d)) if d.len() >= 8 && Hdr::parse(&d).btype == key.0 => scan(&d, &blocks, row, sector),
                        _ => row.undecodable += 1,
                    }
                }
                let mut g = rows.lock().unwrap();
                for (k, r) in local {
                    let t = g.entry(k).or_default();
                    t.blocks += r.blocks;
                    t.undecodable += r.undecodable;
                    t.bytes += r.bytes;
                    t.hits_be += r.hits_be;
                    t.hits_le += r.hits_le;
                    t.with_hit_be += r.with_hit_be;
                    t.with_hit_le += r.with_hit_le;
                    for (ty, n) in r.target_types {
                        *t.target_types.entry(ty).or_default() += n;
                    }
                    for (ty, n) in r.target_types_le {
                        *t.target_types_le.entry(ty).or_default() += n;
                    }
                    if t.example.is_none() {
                        t.example = r.example;
                    }
                }
            });
        }
    });
    for ((t, cf), r) in rows.lock().unwrap().iter() {
        // targets as "type: big-endian / little-endian", the five types with the largest excess
        let mut ex: Vec<(i64, u16)> = r.target_types.keys().chain(r.target_types_le.keys()).map(|t| (r.target_types.get(t).copied().unwrap_or(0) as i64 - r.target_types_le.get(t).copied().unwrap_or(0) as i64, *t)).collect();
        ex.sort_unstable_by_key(|x| std::cmp::Reverse(*x));
        ex.dedup();
        let tts = ex.iter().take(5).map(|(_, t)| format!("{t:#04x}: {}/{}", r.target_types.get(t).copied().unwrap_or(0), r.target_types_le.get(t).copied().unwrap_or(0))).collect::<Vec<_>>().join(", ");
        println!(
            "INFO type {t:#04x} CF={cf}: {} blocks ({} not decoded), {} decoded bytes; big-endian hits {} in {} blocks, little-endian (null) {} in {} blocks; targets (type: big/little) with the largest excess: {tts}",
            r.blocks, r.undecodable, r.bytes, r.hits_be, r.with_hit_be, r.hits_le, r.with_hit_le
        );
        if let Some(e) = &r.example {
            println!("INFO   e.g. {e}");
        }
    }
    let mut bad = 0;
    for &(t, want) in expect {
        let g = rows.lock().unwrap();
        let (mut be, mut le) = (0u64, 0u64);
        for ((ty, _), r) in g.iter().filter(|((ty, cf), _)| *ty == t && *cf == 1) {
            let _ = ty;
            let (b, l) = holds_refs(r);
            be += b;
            le += l;
        }
        let yes = be >= 1000 && be >= 20 * le.max(1);
        let no = be <= 3 * le + 10;
        let ok = if want { yes } else { no };
        bad += (!ok) as i32;
        println!("{} CF=1 blocks of type {t:#04x} {} BLOCK_IDs of data blocks (big-endian hits {be}, little-endian null {le})", if ok { "PASS" } else { "FAIL" }, if want { "hold" } else { "show no excess of" });
    }
    if !expect.is_empty() {
        println!("{} {bad} expectations not met", if bad == 0 { "SUMMARY PASS" } else { "SUMMARY FAIL" });
    }
    (bad > 0) as i32
}
