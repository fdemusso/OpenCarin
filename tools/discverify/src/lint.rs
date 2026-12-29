//! `discverify lint <iso>`: one pass over a disc that must come back clean before the image is burned.
//!
//! Own checks (this file): the block chain of both DB files has no gap and no overlap and ends with the file; every
//! zlib block inflates to its UNCOMPRESSED_SIZE and its stream fits the sectors its BLOCK_ID names; every BLOCK_ID
//! stored in the blocks of types 0x07, 0x0A, 0x0C, 0x0D, 0x0E, 0x0F, 0x11 and 0x04 names a block that starts at that
//! sector, has that length and has the type the reference needs.
//! Delegated (the existing oracles, run as they are): `layout --no-counts` (superblock, RECORD_SIZE_TABLE, BLOCK_MAP),
//! `system-blocks` (0x07, 0x0A, the tries, 0x0C) and the registry's spatial-index check for the 0x07 layer directory
//! and the 0x08 grids (`tools/verify/check_spatial_index.py`, the one Python step left; `--no-spatial` skips it and
//! the result then says so).
use crate::disc::{be16, be32, inflate, Disc, Hdr, SECTOR, WINDOW};
use crate::layout::{walk_chain, Info};
use crate::tmcgeom::{calibrate, layout_table, tile_data};
use std::collections::{BTreeMap, HashMap};
use std::process::Command;

#[derive(Default)]
pub struct Findings {
    pub checked: BTreeMap<&'static str, u64>,
    pub bad: BTreeMap<&'static str, u64>,
    pub examples: BTreeMap<&'static str, Vec<String>>,
    /// the block being read (sector) and, per check, the blocks in which it failed
    pub cur: u32,
    pub bad_src: BTreeMap<&'static str, std::collections::BTreeSet<u32>>,
}

impl Findings {
    pub fn ok(&mut self, what: &'static str) {
        *self.checked.entry(what).or_default() += 1;
    }
    pub fn fail(&mut self, what: &'static str, msg: String) {
        *self.checked.entry(what).or_default() += 1;
        *self.bad.entry(what).or_default() += 1;
        self.bad_src.entry(what).or_default().insert(self.cur);
        let e = self.examples.entry(what).or_default();
        if e.len() < 3 {
            e.push(msg);
        }
    }
}

/// Run the check of this binary named `args` as a child process: (exit code, FAIL lines, last line).
fn delegate(args: &[&str]) -> (i32, Vec<String>, String) {
    let exe = std::env::current_exe().expect("own path");
    let out = Command::new(exe).args(args).output().expect("child process");
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let fails: Vec<String> = text.lines().filter(|l| l.starts_with("FAIL")).take(5).map(|s| s.to_string()).collect();
    let last = text
        .lines()
        .rev()
        .find(|l| l.starts_with("SUMMARY") || l.starts_with("PASS") || l.starts_with("FAIL"))
        .or_else(|| text.lines().rev().find(|l| !l.trim().is_empty()))
        .unwrap_or("")
        .to_string();
    (out.status.code().unwrap_or(1), fails, last)
}

/// The existing oracles, run as they are, one verdict each.
#[allow(clippy::too_many_arguments)]
fn delegated(
    disc: &Disc,
    path: &str,
    blocks: &HashMap<u32, Info>,
    table: &HashMap<u16, u16>,
    dbrel: u16,
    subrel: u16,
    spatial: bool,
    verdicts: &mut Vec<(String, Option<bool>, String)>,
) {
    let (c, fails, last) = delegate(&["layout", path, "--no-counts"]);
    verdicts.push(("superblock, RECORD_SIZE_TABLE, BLOCK_MAP (layout --no-counts)".into(), Some(c == 0), format!("{last} {}", fails.join(" | "))));
    let (c, fails, last) = delegate(&["system-blocks", path]);
    verdicts.push(("system blocks, tries, 0x0C (system-blocks)".into(), Some(c == 0), format!("{last} {}", fails.join(" | "))));
    let (c, fails, last) = delegate(&["tmc-index", "--iso", path, "--geometry"]);
    verdicts.push(("TMC chains and indexes 0x17..0x1B, 0x19 links and geometry (tmc-index --geometry)".into(), Some(c == 0), format!("{last} {}", fails.join(" | "))));
    let (c, fails, last) = delegate(&["oracle-scale-layers", "--iso", path]);
    verdicts.push(("scale layers 0x14-0x16, 0x1C-0x1E, every block (oracle-scale-layers)".into(), Some(c == 0), format!("{last} {}", fails.join(" | "))));
    let (c, fails, last) = delegate(&["tmc-locations", path, "--s12", "--stride", "1"]);
    verdicts.push(("TMC location records 0x17 and section 12 of every tile (tmc-locations --s12 --stride 1)".into(), Some(c == 0), format!("{last} {}", fails.join(" | "))));
    if spatial {
        let (ok, msg) = crate::spatial::check(disc, blocks, table, dbrel, subrel);
        verdicts.push(("0x07 layer directory, 0x08 grids, 0x09 cells, tiles reached, lookup at every tile centre (spatial.rs)".into(), Some(ok), msg));
    } else {
        verdicts.push(("0x07 layer directory and spatial index".into(), None, "skipped (--no-spatial)".into()));
    }
}

pub fn run(path: &str, spatial: bool, selftest: bool, baseline: Option<&str>, pointers_only: bool) -> i32 {
    let disc = match Disc::open(path) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    let mut verdicts: Vec<(String, Option<bool>, String)> = Vec::new();

    // chain: gaps, overlaps, length
    let mut blocks: HashMap<u32, Info> = HashMap::new();
    let mut chain_msg = Vec::new();
    for idx in 0..2 {
        let f = &disc.files[idx];
        let data = disc.img.read(f, 0, f.size as usize);
        let ch = walk_chain(data, idx, &mut blocks);
        if let Some((s, bid, v)) = ch.error {
            chain_msg.push(format!("{}: sector {s:#x} holds BLOCK_ID {bid:#010x}, expected one naming {v:#x}", f.path));
        } else if ch.end != f.size as usize / SECTOR {
            chain_msg.push(format!("{}: chain ends at sector {} of {}", f.path, ch.end, f.size as usize / SECTOR));
        }
    }
    let covered: u64 = blocks.values().map(|b| b.0 as u64).sum();
    let filesec: u64 = disc.files.iter().map(|f| f.size as u64 / SECTOR as u64).sum();
    verdicts.push((
        "block chain: no gap, no overlap, ends with each file".into(),
        Some(chain_msg.is_empty() && covered == filesec),
        format!("{} blocks cover {covered} of {filesec} sectors; {}", blocks.len(), chain_msg.join("; ")),
    ));

    let (table, dbrel) = layout_table(&disc);
    let subrel = calibrate(&disc, &table, dbrel, be16(disc.raw(0, 2), 0x22));
    let mut l = Findings::default();

    // zlib blocks fit and inflate to their UNCOMPRESSED_SIZE
    let mut buf = Vec::new();
    let mut sectors: Vec<(u32, u8, u16)> = blocks.iter().map(|(s, b)| (*s, b.0, b.1)).collect();
    sectors.sort_unstable();
    for &(s, len, _) in &sectors {
        let h = Hdr::parse(disc.raw(s as usize, 1));
        if h.cf == 2 {
            let raw = disc.raw(s as usize, len as usize);
            if !inflate(raw, &mut buf) {
                l.fail("CF=2 block inflates", format!("sector {s:#x}: zlib error"));
            } else if buf.len() != h.us as usize * SECTOR - 8 {
                l.fail("CF=2 block inflates to UNCOMPRESSED_SIZE", format!("sector {s:#x}: {} bytes, header says {} sectors", buf.len() + 8, h.us));
            } else {
                l.ok("CF=2 block inflates to UNCOMPRESSED_SIZE");
            }
        }
    }

    // every pointer of every block (ptrlint.rs)
    if selftest {
        return self::selftest(&disc, &blocks, &table, dbrel, subrel);
    }
    let out = crate::ptrlint::check(&disc, &blocks, &table, dbrel, subrel, &[]);
    for (k, n) in out.f.checked.iter() {
        *l.checked.entry(k).or_default() += n;
    }
    for (k, n) in out.f.bad.iter() {
        *l.bad.entry(k).or_default() += n;
    }
    for (k, v) in out.f.examples.iter() {
        l.examples.entry(k).or_default().extend(v.iter().cloned());
    }
    for (k, v) in out.f.bad_src.iter() {
        l.bad_src.entry(k).or_default().extend(v.iter().copied());
    }
    let checked_total: u64 = l.checked.values().sum();
    let bad_total: u64 = l.bad.values().sum();
    // a failure inside a block the superblock cannot reach never breaks the unit, but it is still reported, apart
    let mut live_bad = 0u64;
    let mut dead_bad = 0u64;
    for (k, n) in &l.checked {
        let b = l.bad.get(k).copied().unwrap_or(0);
        let dead = l.bad_src.get(k).map_or(0, |v| v.iter().filter(|s| !out.reach.contains(s)).count());
        let total = l.bad_src.get(k).map_or(0, |v| v.len());
        live_bad += (total - dead) as u64;
        dead_bad += dead as u64;
        println!(
            "  {} {k}: {n} checked, {b} bad{}",
            if b == 0 { "ok  " } else if total == dead { "dead" } else { "FAIL" },
            if b != 0 { format!(" (in {total} blocks, {dead} of them unreachable)") } else { String::new() }
        );
        for e in l.examples.get(k).into_iter().flatten() {
            println!("       {e}");
        }
    }
    // A pointer column names blocks of one type, in a large share of the records. Words that name the few blocks at the very start of the
    // disc (0x07, 0x0A, 0x0B, 0x12, 0x13: sectors 0..16) are small integers (0x304, 2, 0x201), and a column whose words name many types is noise.
    println!("  census: columns where unexplained BLOCK_ID-like words are at least 0.2% of the records and name one block type in 80% of the cases");
    let mut pointer_like = 0;
    let mut noisy = 0;
    for ((t, sec, col), (hits, recs)) in &out.cols {
        if *hits < 20 || *hits * 500 < *recs {
            continue;
        }
        let tys = &out.col_types[&(*t, *sec, *col)];
        let (top_t, top_n) = tys.iter().max_by_key(|(_, n)| **n).map(|(k, v)| (*k, *v)).unwrap();
        let small_int = matches!(top_t, 0x07 | 0x0A | 0x0B | 0x12 | 0x13);
        // a pointer column names many different blocks; a constant or a handful of values is data
        let distinct = out.col_distinct.get(&(*t, *sec, *col)).copied().unwrap_or(0) as u64;
        if top_n * 5 >= hits * 4 && !small_int && distinct >= (*hits).min(64) / 2 {
            pointer_like += 1;
            println!("    UNEXPLAINED POINTER COLUMN {t:#04x} {} +{col:#x}: {hits} / {recs} words name blocks of type {top_t:#04x}, {distinct}+ distinct values", if *sec == 255 { "header".to_string() } else { format!("S{sec}") });
            for (b, o, v) in out.col_ex.get(&(*t, *sec, *col)).into_iter().flatten() {
                println!("         block {b:#x} +{o:#x} holds {v:#010x}");
            }
        } else {
            noisy += 1;
        }
    }
    println!("    {pointer_like} pointer-like columns left, {noisy} columns explained as data");
    if !pointers_only {
        verdicts.push(("census: no column of BLOCK_ID-like words that no check explains".into(), Some(pointer_like == 0), format!("{pointer_like} unexplained pointer-like columns ({noisy} data columns)")));
    }
    verdicts.push((
        "every pointer of every reachable block".into(),
        Some(live_bad == 0),
        format!("{checked_total} checked, {bad_total} bad, {live_bad} reachable blocks with a bad pointer ({dead_bad} unreachable)"),
    ));
    let orphan_total: u64 = out.orphans.values().sum();
    println!("  blocks the superblock cannot reach, by type: {:?}", out.orphans.iter().map(|(t, n)| format!("{t:#04x}: {n}")).collect::<Vec<_>>());
    match baseline {
        None => verdicts.push(("no block is unreachable from the superblock".into(), Some(orphan_total == 0), format!("{orphan_total} unreachable of {}", blocks.len()))),
        Some(b) => {
            // an unreachable block is a mistake only if the disc this one comes from did not have it already
            let base = orphans_of(b);
            let worse: Vec<String> = out.orphans.iter().filter(|(t, n)| **n > base.get(*t).copied().unwrap_or(0)).map(|(t, n)| format!("{t:#04x}: {n} against {}", base.get(t).copied().unwrap_or(0))).collect();
            verdicts.push((
                format!("no more unreachable blocks than the baseline {b}"),
                Some(worse.is_empty()),
                format!("{orphan_total} unreachable, baseline {:?}; more than the baseline: {worse:?}", base.iter().map(|(t, n)| format!("{t:#04x}: {n}")).collect::<Vec<_>>()),
            ));
        }
    }

    // delegated oracles
    if !pointers_only {
        delegated(&disc, path, &blocks, &table, dbrel, subrel, spatial, &mut verdicts);
    }

    println!();
    let mut pass = true;
    for (name, v, msg) in &verdicts {
        let tag = match v {
            Some(true) => "PASS",
            Some(false) => {
                pass = false;
                "FAIL"
            }
            None => {
                pass = false;
                "NOT RUN"
            }
        };
        println!("{tag} {name}: {msg}");
    }
    if pointers_only {
        println!("(--pointers: census and the other subcommands not judged)");
    }
    println!("{}", if pass { "LINT PASS" } else { "LINT FAIL (a skipped step counts as not passed)" });
    if pass {
        0
    } else {
        1
    }
}

/// `lint --selftest`: corrupt one pointer of every class of the catalog in memory and require that the matching check reports
/// it, in the block that was corrupted. A linter that passes a disc proves nothing until it is seen to fail a bad one.
fn selftest(disc: &Disc, blocks: &HashMap<u32, Info>, table: &HashMap<u16, u16>, dbrel: u16, subrel: u16) -> i32 {
    let out = crate::ptrlint::check(disc, blocks, table, dbrel, subrel, crate::ptrlint::BATTERY);
    let mut missed = 0;
    for (m, ch) in crate::ptrlint::BATTERY.iter().zip(&out.chosen) {
        let (found, here) = match ch {
            None => (false, false),
            Some(s) => (out.f.bad.get(m.expect).copied().unwrap_or(0) > 0, out.f.bad_src.get(m.expect).map_or(false, |v| v.contains(s))),
        };
        // a pointer into another block can be reported by the block that holds the other end of a pair; the check still has to fire
        let verdict = if ch.is_none() {
            "NO BLOCK TO CORRUPT"
        } else if here {
            "detected in the corrupted block"
        } else if found {
            "detected (reported by another block)"
        } else {
            "MISSED"
        };
        if !found {
            missed += 1;
        }
        println!("  {} type {:#04x} S{} rec {} +{} {:+}: {} ({})", if found { "ok  " } else { "FAIL" }, m.ty, m.sec, m.rec, m.field, m.delta, verdict, m.expect);
    }
    println!("{}", if missed == 0 { "SELFTEST PASS: every corrupted pointer was reported" } else { "SELFTEST FAIL: a corrupted pointer went unnoticed" });
    (missed != 0) as i32
}

/// unreachable blocks by type of an image
fn orphans_of(path: &str) -> BTreeMap<u16, u64> {
    let disc = Disc::open(path).expect("baseline image");
    let mut blocks: HashMap<u32, Info> = HashMap::new();
    for idx in 0..2 {
        let f = &disc.files[idx];
        walk_chain(disc.img.read(f, 0, f.size as usize), idx, &mut blocks);
    }
    let (table, dbrel) = layout_table(&disc);
    let subrel = calibrate(&disc, &table, dbrel, be16(disc.raw(0, 2), 0x22));
    crate::ptrlint::check(&disc, &blocks, &table, dbrel, subrel, &[]).orphans
}
