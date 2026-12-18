//! `discverify closure <iso> --keep it,fr,de`: what leaving every other country out would cut, read only.
//!
//! Uses the attribution of `country-space`: a block is removable when countries reach it (by a link, or by position for road
//! tiles nobody links to) and none of them is kept. Everything else stays: blocks of a kept country, shared blocks, and
//! blocks no country reaches. The report then looks for what still points into the removable set from a block that stays:
//! every decoded block outside the set is scanned for big-endian u32 values naming a removable block (sector starts a block,
//! length byte equal), by (type of the source, type of the target). The same bytes read little-endian are the null model
//! (chance gives some hits: `block-refs`, CODEC-0029), so a pair is real when its big-endian count is far above the null one.
//! Block-level only: an offset into the target is not followed (S6 twin offsets, `0x10` S4 offsets, `0x17` offsets sit next to
//! such a BLOCK_ID and are rewritten with it, `refs.rs`).
use crate::countryspace::attribute;
use crate::disc::{quietly, Disc, Hdr};
use crate::tmcgeom::tile_data;
use std::collections::{BTreeMap, HashMap};
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

fn mib(sectors: u64) -> f64 {
    sectors as f64 * 512.0 / 1048576.0
}

#[derive(Default, Clone)]
struct Pair {
    be: u64,
    le: u64,
    src_blocks: u64,
    example: Option<String>,
}

pub fn run(path: &str, keep: &[String], jobs: usize, list: Option<&str>, require: &[(u16, u16)]) -> i32 {
    let disc = match Disc::open(path) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    let at = attribute(&disc, jobs);
    let want: Vec<String> = keep.iter().map(|k| k.to_lowercase()).collect();
    let known: Vec<String> = at.countries.iter().map(|c| c.iso.clone()).collect();
    if let Some(bad) = want.iter().find(|k| !known.contains(k)) {
        eprintln!("unknown country {bad}; the disc has {}", known.join(" "));
        return 2;
    }
    let keep_mask: u64 = at.countries.iter().enumerate().filter(|(_, c)| want.contains(&c.iso)).fold(0, |m, (i, _)| m | 1 << i);
    println!("INFO keep {} ({} of {} countries)", want.join(", "), want.len(), at.countries.len());

    // removable set: sector -> (length, type, estimated)
    let mut removable: HashMap<u32, (u8, u16, bool)> = HashMap::new();
    let (mut kept_sectors, mut total) = (0u64, 0u64);
    for (&s, &(len, t)) in &at.cx.blocks {
        total += len as u64;
        let (m, est) = match at.owner.get(&s) {
            Some(&m) => (m, false),
            None => (at.estimated.get(&s).copied().unwrap_or(0), true),
        };
        if m != 0 && m & keep_mask == 0 {
            removable.insert(s, (len, t, est));
        } else {
            kept_sectors += len as u64;
        }
    }
    let rem_sectors: u64 = removable.values().map(|b| b.0 as u64).sum();
    let est_sectors: u64 = removable.values().filter(|b| b.2).map(|b| b.0 as u64).sum();
    println!(
        "INFO removable {} blocks, {rem_sectors} sectors ({:.1} MiB, of which {:.1} MiB estimated by position); staying {kept_sectors} sectors ({:.1} MiB) of {total}",
        removable.len(),
        mib(rem_sectors),
        mib(est_sectors),
        mib(kept_sectors)
    );
    let mut by_type: BTreeMap<u16, (u64, u64)> = BTreeMap::new();
    for (len, t, _) in removable.values() {
        let e = by_type.entry(*t).or_default();
        e.0 += 1;
        e.1 += *len as u64;
    }
    for (t, (n, sec)) in &by_type {
        println!("INFO   removable type {t:#04x}: {n} blocks, {:.1} MiB", mib(*sec));
    }
    if let Some(p) = list {
        if let Ok(mut f) = std::fs::File::create(p) {
            let _ = writeln!(f, "sector,length,type,estimated");
            let mut v: Vec<_> = removable.iter().collect();
            v.sort_unstable_by_key(|x| *x.0);
            for (s, (len, t, est)) in v {
                let _ = writeln!(f, "{s},{len},{t:#04x},{}", *est as u8);
            }
        }
    }

    // scan the blocks that stay
    let todo: Vec<u32> = {
        let mut v: Vec<u32> = at.cx.blocks.keys().filter(|s| !removable.contains_key(s)).copied().collect();
        v.sort_unstable();
        v
    };
    println!("INFO scanning {} blocks that stay for references into the removable set", todo.len());
    let next = AtomicUsize::new(0);
    let pairs: Mutex<BTreeMap<(u16, u16), Pair>> = Mutex::new(BTreeMap::new());
    let undecoded = AtomicUsize::new(0);
    let (table, dbrel, subrel) = (&at.cx.table, at.cx.dbrel, at.cx.subrel);
    std::thread::scope(|sc| {
        for _ in 0..jobs.max(1) {
            sc.spawn(|| {
                let mut local: BTreeMap<(u16, u16), Pair> = BTreeMap::new();
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(&s) = todo.get(i) else { break };
                    let (len, st) = at.cx.blocks[&s];
                    let d = match quietly(|| tile_data(&disc, s, table, dbrel, subrel).1) {
                        Ok(Some(d)) if d.len() >= 8 => d,
                        _ => {
                            // a flag without decoder: look at the raw bytes of the block
                            undecoded.fetch_add(1, Ordering::Relaxed);
                            let raw = disc.raw(s as usize, len as usize);
                            if Hdr::parse(raw).cf & 1 == 0 {
                                continue;
                            }
                            raw.to_vec()
                        }
                    };
                    let mut seen: HashMap<u16, (bool, bool)> = HashMap::new();
                    for p in 4..d.len().saturating_sub(3) {
                        let x = u32::from_be_bytes([d[p], d[p + 1], d[p + 2], d[p + 3]]);
                        for (v, be) in [(x, true), (x.swap_bytes(), false)] {
                            let l = (v & 0xFF) as u8;
                            if l == 0 || l > 96 {
                                continue;
                            }
                            if let Some(&(rl, rt, _)) = removable.get(&(v >> 8)) {
                                if rl == l {
                                    let e = local.entry((st, rt)).or_default();
                                    if be {
                                        e.be += 1;
                                        if e.example.is_none() {
                                            e.example = Some(format!("block {s:#x} offset {p:#x} -> {v:#010x}"));
                                        }
                                    } else {
                                        e.le += 1;
                                    }
                                    let f = seen.entry(rt).or_default();
                                    if be {
                                        f.0 = true;
                                    } else {
                                        f.1 = true;
                                    }
                                }
                            }
                        }
                    }
                    for (rt, f) in seen {
                        if f.0 {
                            local.entry((st, rt)).or_default().src_blocks += 1;
                        }
                    }
                }
                let mut g = pairs.lock().unwrap();
                for (k, r) in local {
                    let t = g.entry(k).or_default();
                    t.be += r.be;
                    t.le += r.le;
                    t.src_blocks += r.src_blocks;
                    if t.example.is_none() {
                        t.example = r.example;
                    }
                }
            });
        }
    });
    let pairs = pairs.into_inner().unwrap();
    println!("INFO {} blocks that stay could not be decoded (CF=1 flags without decoder are scanned raw)", undecoded.load(Ordering::Relaxed));
    println!("\nREFERENCES FROM BLOCKS THAT STAY INTO THE REMOVABLE SET (source type -> target type: big-endian hits in N source blocks, little-endian null hits)");
    let mut rows: Vec<_> = pairs.iter().filter(|(_, p)| p.be > 0).collect();
    rows.sort_by_key(|(_, p)| std::cmp::Reverse(p.be as i64 - p.le as i64));
    let mut real = 0u64;
    for ((st, rt), p) in rows {
        let excess = p.be.saturating_sub(p.le * 3);
        real += (excess > 0) as u64;
        println!(
            "  {st:#04x} -> {rt:#04x}: {:>9} hits in {:>7} blocks, null {:>7}{}",
            p.be,
            p.src_blocks,
            p.le,
            if excess > 0 { format!("   REAL  e.g. {}", p.example.as_deref().unwrap_or("")) } else { String::new() }
        );
    }
    println!("INFO {real} (source type, target type) pairs with references into the removable set that the null model does not explain");
    // pairs the caller says must be there (big-endian hits above three times the null count and at least 1,000)
    let mut bad = 0;
    for &(st, rt) in require {
        let p = pairs.get(&(st, rt)).cloned().unwrap_or_default();
        let ok = p.be >= 1000 && p.be > 3 * p.le;
        bad += (!ok) as i32;
        println!("{} blocks of type {st:#04x} that stay point at removable blocks of type {rt:#04x} (hits {}, null {}, {} source blocks)", if ok { "PASS" } else { "FAIL" }, p.be, p.le, p.src_blocks);
    }
    if !require.is_empty() {
        println!("{} {bad} required pairs missing", if bad == 0 { "SUMMARY PASS" } else { "SUMMARY FAIL" });
    }
    (bad > 0) as i32
}
