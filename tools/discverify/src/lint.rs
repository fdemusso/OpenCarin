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
struct Findings {
    checked: BTreeMap<&'static str, u64>,
    bad: BTreeMap<&'static str, u64>,
    examples: BTreeMap<&'static str, Vec<String>>,
}

impl Findings {
    fn ok(&mut self, what: &'static str) {
        *self.checked.entry(what).or_default() += 1;
    }
    fn fail(&mut self, what: &'static str, msg: String) {
        *self.checked.entry(what).or_default() += 1;
        *self.bad.entry(what).or_default() += 1;
        let e = self.examples.entry(what).or_default();
        if e.len() < 3 {
            e.push(msg);
        }
    }
}

struct Lint<'a> {
    blocks: &'a HashMap<u32, Info>,
    f: Findings,
}

impl Lint<'_> {
    /// `bid` must start a block of type `want` and have the length it names.
    fn refer(&mut self, what: &'static str, from: u32, bid: u32, want: u16) {
        match self.blocks.get(&(bid >> 8)) {
            Some(b) if b.1 == want && b.0 as u32 == (bid & 0xFF) => self.f.ok(what),
            Some(b) => self.f.fail(what, format!("block {from:#x} -> {bid:#x}: found type {:#04x} length {} (want {want:#04x}, length {})", b.1, b.0, bid & 0xFF)),
            None => self.f.fail(what, format!("block {from:#x} -> {bid:#x}: no block starts there")),
        }
    }
}

/// Run the check of this binary named `args` as a child process: (exit code, FAIL lines, last line).
fn delegate(args: &[&str]) -> (i32, Vec<String>, String) {
    let exe = std::env::current_exe().expect("own path");
    let out = Command::new(exe).args(args).output().expect("child process");
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let fails: Vec<String> = text.lines().filter(|l| l.starts_with("FAIL")).take(5).map(|s| s.to_string()).collect();
    let last = text.lines().rev().find(|l| l.starts_with("SUMMARY") || l.starts_with("PASS") || l.starts_with("FAIL")).unwrap_or("").to_string();
    (out.status.code().unwrap_or(1), fails, last)
}

pub fn run(path: &str, spatial: bool) -> i32 {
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
    let mut l = Lint { blocks: &blocks, f: Findings::default() };

    // zlib blocks fit and inflate to their UNCOMPRESSED_SIZE
    let mut buf = Vec::new();
    let mut sectors: Vec<(u32, u8, u16)> = blocks.iter().map(|(s, b)| (*s, b.0, b.1)).collect();
    sectors.sort_unstable();
    for &(s, len, _) in &sectors {
        let h = Hdr::parse(disc.raw(s as usize, 1));
        if h.cf == 2 {
            let raw = disc.raw(s as usize, len as usize);
            if !inflate(raw, &mut buf) {
                l.f.fail("CF=2 block inflates", format!("sector {s:#x}: zlib error"));
            } else if buf.len() != h.us as usize * SECTOR - 8 {
                l.f.fail("CF=2 block inflates to UNCOMPRESSED_SIZE", format!("sector {s:#x}: {} bytes, header says {} sectors", buf.len() + 8, h.us));
            } else {
                l.f.ok("CF=2 block inflates to UNCOMPRESSED_SIZE");
            }
        }
    }

    // references
    let _ = WINDOW;
    for &(s, len, t) in &sectors {
        if !matches!(t, 0x07 | 0x0A | 0x0C | 0x0D | 0x0E | 0x0F | 0x11 | 0x04) {
            continue;
        }
        let bid = (s << 8) | len as u32;
        let d = match crate::disc::quietly(|| tile_data(&disc, s, &table, dbrel, subrel).1) {
            Ok(Some(d)) => d,
            _ => {
                l.f.fail("block decodes", format!("sector {s:#x} type {t:#04x}: no decoded data"));
                continue;
            }
        };
        match t {
            0x07 => {
                for i in 0..12 {
                    let b = be32(&d, 0x14 + 28 * i);
                    // layer 8 names the 0x1B TMC index; a zero BLOCK_ID is an unused layer slot
                    if b != 0 {
                        l.refer("0x07 layer directory -> 0x08 grid (0x1B for layer 8)", bid, b, if i == 8 { 0x1B } else { 0x08 });
                    }
                }
                let (o1, n1) = (be16(&d, 0x0C) as usize, be16(&d, 0x0E) as usize);
                for i in 0..n1 {
                    l.refer("0x07 S1 -> 0x18 TMC table index", bid, be32(&d, o1 + 20 * i), 0x18);
                }
            }
            0x0A => {
                let (o0, n0) = (be16(&d, 8) as usize, be16(&d, 10) as usize);
                let (o3, n3) = (be16(&d, 20) as usize, be16(&d, 22) as usize);
                for i in 0..n0 {
                    let r = be32(&d, o0 + 8 * i + 4) as usize;
                    let (cb, cid) = (be32(&d, r), be16(&d, r + 0x28));
                    if cid != 0x400 && cb != 0 {
                        l.refer("0x0A country -> 0x0D city trie", bid, cb, 0x0D);
                    }
                }
                for i in 0..n3 {
                    l.refer("0x0A S3 -> 0x11 POI trie", bid, be32(&d, o3 + 12 * i), 0x11);
                }
            }
            0x0D | 0x0F | 0x11 => {
                let (off, cnt) = (be16(&d, 8) as usize, be16(&d, 10) as usize);
                for i in 0..cnt {
                    let o = off + 12 * i;
                    if o + 12 > d.len() {
                        l.f.fail("trie record inside its block", format!("block {bid:#x}: record {i} past the end"));
                        break;
                    }
                    let want = if d[o + 5] == 1 { t - 1 } else { t };
                    l.refer(
                        match t {
                            0x0D => "0x0D trie record -> 0x0C (leaf) or 0x0D",
                            0x0F => "0x0F trie record -> 0x0E (leaf) or 0x0F",
                            _ => "0x11 trie record -> 0x10 (leaf) or 0x11",
                        },
                        bid,
                        be32(&d, o),
                        want,
                    );
                }
            }
            0x0C => {
                let (o1, n1) = (be16(&d, 12) as usize, be16(&d, 14) as usize);
                for i in 0..n1 {
                    let o = o1 + 24 * i;
                    let (rb, tl) = (be32(&d, o), be32(&d, o + 0x0C));
                    if rb != 0 {
                        l.refer("0x0C city record -> 0x0F road trie", bid, rb, 0x0F);
                    }
                    if tl != 0 {
                        l.refer("0x0C city record -> 0x00 centre tile", bid, tl, 0x00);
                    }
                }
                for at in [20usize, 28] {
                    let (o, n) = (be16(&d, at) as usize, be16(&d, at + 2) as usize);
                    for i in 0..n {
                        l.refer("0x0C S3/S5 -> 0x11 POI trie", bid, be32(&d, o + 12 * i), 0x11);
                    }
                }
            }
            0x0E => {
                for k in crate::road0e::decode_s2_links(&d, &table) {
                    l.refer("0x0E S2 link -> 0x00 tile", bid, k.tile_block_id, 0x00);
                }
            }
            0x04 => l.refer("0x04 -> 0x00 tile", bid, be32(&d, 0x0C), 0x00),
            _ => {}
        }
    }
    let checked_total: u64 = l.f.checked.values().sum();
    let bad_total: u64 = l.f.bad.values().sum();
    for (k, n) in &l.f.checked {
        let b = l.f.bad.get(k).copied().unwrap_or(0);
        println!("  {} {k}: {n} checked, {b} bad", if b == 0 { "ok  " } else { "FAIL" });
        for e in l.f.examples.get(k).into_iter().flatten() {
            println!("       {e}");
        }
    }
    verdicts.push(("references and zlib sizes".into(), Some(bad_total == 0), format!("{checked_total} checked, {bad_total} bad")));

    // delegated oracles
    let (c, fails, last) = delegate(&["layout", path, "--no-counts"]);
    verdicts.push(("superblock, RECORD_SIZE_TABLE, BLOCK_MAP (layout --no-counts)".into(), Some(c == 0), format!("{last} {}", fails.join(" | "))));
    let (c, fails, last) = delegate(&["system-blocks", path]);
    verdicts.push(("system blocks, tries, 0x0C (system-blocks)".into(), Some(c == 0), format!("{last} {}", fails.join(" | "))));
    if spatial {
        let out = Command::new("uv").args(["run", "--with", "numpy", "python", "tools/verify/check_spatial_index.py", "--iso", path]).output();
        match out {
            Ok(o) => {
                let text = String::from_utf8_lossy(&o.stdout).to_string();
                let last = text.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").to_string();
                verdicts.push(("0x07 layer directory and spatial index (check_spatial_index.py)".into(), Some(o.status.success()), last));
            }
            Err(e) => verdicts.push(("0x07 layer directory and spatial index".into(), None, format!("could not start uv: {e}"))),
        }
    } else {
        verdicts.push(("0x07 layer directory and spatial index".into(), None, "skipped (--no-spatial)".into()));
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
    println!("{}", if pass { "LINT PASS" } else { "LINT FAIL (a skipped step counts as not passed)" });
    if pass {
        0
    } else {
        1
    }
}
