//! `discverify oracle-type00`: port of the driver of tools/verify/oracle_type00.py. Qualifies the
//! structural oracle (`oracle00::check`) on every CF=0 / CF=2 type 0x00 tile, then applies it to
//! the CF=1 tiles (decoded with the per-disc sub-revision). Single threaded, one block at a time.
use crate::cf1;
use crate::disc::{be16, inflate, quietly, Disc};
use crate::oracle00::{self, Fail};
use crate::pyrandom::PyRandom;
use crate::tmcgeom::{calibrate, layout_table};
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub const DISCS: [&str; 2] = ["dataset/NAV_DB_21708.ISO", "dataset/NAV_DB_21734.ISO"];

pub struct Opts {
    pub isos: Vec<String>,
    pub cfs: BTreeSet<u8>,
    pub subrel: Option<u16>,
    pub sample: usize,
    pub seed: u64,
    pub pad_zero: bool,
    pub examples: usize,
}

/// `--cf 0,2` -> {0, 2}
pub fn parse_cfs(s: &str) -> Result<BTreeSet<u8>, String> {
    s.split(',').map(|c| c.trim().parse::<u8>().map_err(|_| format!("bad --cf value {c:?}"))).collect()
}

/// Decode one block the way the Python driver does and run the oracle on it.
fn check_block(disc: &Disc, table: &HashMap<u16, u16>, dbrel: u16, subrel: u16, item: (u32, u8, u32), pad_zero: bool) -> Vec<Fail> {
    let (sector, cf, len) = item;
    let raw = disc.raw(sector as usize, len as usize);
    match cf {
        0 => oracle00::check(raw, table, None, pad_zero),
        2 => {
            let mut body = Vec::new();
            if !inflate(raw, &mut body) {
                return vec![("decode", -1, "zlib error".to_string())];
            }
            let mut d = raw[..8].to_vec();
            d.extend_from_slice(&body);
            oracle00::check(&d, table, None, pad_zero)
        }
        _ => match quietly(|| cf1::decode_traced(raw, table, dbrel, subrel)) {
            Err(()) => vec![("decode", -1, "decoder error".to_string())],
            Ok((d, tr)) => oracle00::check(&d, table, Some((&tr, raw)), pad_zero),
        },
    }
}

#[derive(Default)]
struct Tally {
    total: usize,
    pass: usize,
    fail: usize,
    checks: BTreeMap<&'static str, usize>,
    examples: BTreeMap<&'static str, Vec<(u32, i64, String)>>,
}

impl Tally {
    fn add(&mut self, sector: u32, fails: &[Fail], max_examples: usize) {
        self.total += 1;
        if fails.is_empty() {
            self.pass += 1;
        } else {
            self.fail += 1;
        }
        let names: BTreeSet<&'static str> = fails.iter().map(|f| f.0).collect();
        for name in names {
            *self.checks.entry(name).or_default() += 1;
            let ex = self.examples.entry(name).or_default();
            if ex.len() < max_examples {
                let f = fails.iter().find(|f| f.0 == name).unwrap();
                ex.push((sector, f.1, f.2.clone()));
            }
        }
    }
}

pub fn run(o: &Opts) -> i32 {
    let mut rc = 0;
    for path in &o.isos {
        let disc = match Disc::open(path) {
            Ok(d) => d,
            Err(e) => {
                eprintln!("{e}");
                return 2;
            }
        };
        let (table, dbrel) = layout_table(&disc);
        let sb_subrel = be16(disc.raw(0, 2), 0x22);
        let mut todo: Vec<(u32, u8, u32)> = Vec::new();
        disc.walk_strict(|v, h| {
            if h.btype == 0x00 && o.cfs.contains(&h.cf) {
                todo.push((v as u32, h.cf, h.bid & 0xFF));
            }
        });
        if o.sample > 0 {
            let mut rng = PyRandom::new(o.seed);
            let mut by_cf: BTreeMap<u8, Vec<(u32, u8, u32)>> = BTreeMap::new();
            for it in &todo {
                by_cf.entry(it.1).or_default().push(*it);
            }
            todo = by_cf.values().flat_map(|v| rng.sample(v, o.sample.min(v.len()))).collect();
        }
        let subrel = o.subrel.unwrap_or_else(|| if o.cfs.contains(&1) { calibrate(&disc, &table, dbrel, sb_subrel) } else { sb_subrel });
        println!("\n### {path}  DB-REL {dbrel}  subrel {subrel}");
        let mut tallies: BTreeMap<u8, Tally> = BTreeMap::new();
        for item in todo {
            let fails = check_block(&disc, &table, dbrel, subrel, item, o.pad_zero);
            tallies.entry(item.1).or_default().add(item.0, &fails, o.examples);
        }
        println!("{:>2} {:>7} {:>7} {:>7}", "CF", "total", "pass", "fail");
        for cf in &o.cfs {
            let Some(t) = tallies.get(cf) else { continue };
            println!("{cf:>2} {:>7} {:>7} {:>7}", t.total, t.pass, t.fail);
            for (name, n) in &t.checks {
                println!("        {name:<9} {n:>6} blocks");
                for (s, off, det) in &t.examples[name] {
                    println!("            e.g. sector {s} byte {off}: {det}");
                }
            }
            if t.fail > 0 {
                rc = 1;
            }
        }
    }
    rc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cf_list_parses() {
        assert_eq!(parse_cfs("0,2").unwrap(), BTreeSet::from([0, 2]));
        assert_eq!(parse_cfs("1").unwrap(), BTreeSet::from([1]));
        assert!(parse_cfs("a").is_err());
    }

    #[test]
    fn tally_counts_blocks_per_check_and_keeps_examples() {
        let mut t = Tally::default();
        t.add(1, &[], 1);
        t.add(2, &[("names", 5, "x".into()), ("names", 9, "y".into()), ("p18", 7, "z".into())], 1);
        t.add(3, &[("names", 6, "w".into())], 1);
        assert_eq!((t.total, t.pass, t.fail), (3, 1, 2));
        assert_eq!(t.checks["names"], 2); // blocks, not failures
        assert_eq!(t.checks["p18"], 1);
        assert_eq!(t.examples["names"], vec![(2, 5, "x".to_string())]);
    }
}
