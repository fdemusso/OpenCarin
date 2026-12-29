//! `discverify oracle-scale-layers`: port of tools/verify/oracle_scale_layers.py. Structural oracle
//! for the scale-layer blocks 0x14, 0x15, 0x16, 0x1C, 0x1D, 0x1E. It reads the section layout from
//! the block's descriptor and the RECORD_SIZE_TABLE and checks the decoded bytes of any block;
//! CF=0 and CF=2 blocks are the ground truth for the CF=1 output. Single threaded.
use crate::cf1::{self, Trace};
use crate::disc::{be16, bei32, inflate, quietly, Disc};
use crate::oracle00::Fail;
use crate::tmcgeom::{calibrate, layout_table};
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub const DISCS: [&str; 2] = ["dataset/NAV_DB_21708.ISO", "dataset/NAV_DB_21734.ISO"];
pub const TYPES: [u16; 6] = [0x14, 0x15, 0x16, 0x1C, 0x1D, 0x1E];
const NULL_E5: i64 = 4;

pub struct Opts {
    pub isos: Vec<String>,
    pub cfs: BTreeSet<u8>,
    pub types: BTreeSet<u16>,
    pub subrel: Option<u16>,
    pub legacy: bool,
    pub examples: usize,
    /// failures that must be there, check name -> blocks (empty: none may)
    pub expect: crate::expect::Counts,
}

/// `0x14,0x1c` -> {0x14, 0x1c}
pub fn parse_types(s: &str) -> Result<BTreeSet<u16>, String> {
    s.split(',')
        .map(|t| {
            let t = t.trim();
            match t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
                Some(h) => u16::from_str_radix(h, 16),
                None => t.parse::<u16>(),
            }
            .map_err(|_| format!("bad --types value {t:?}"))
        })
        .collect()
}

fn u16at(d: &[u8], o: i64) -> i64 {
    assert!(o >= 0 && (o as usize) + 2 <= d.len(), "read at {o} outside the block ({} bytes)", d.len());
    u16::from_be_bytes([d[o as usize], d[o as usize + 1]]) as i64
}

fn i32at(d: &[u8], o: i64) -> i64 {
    assert!(o >= 0 && (o as usize) + 4 <= d.len(), "read at {o} outside the block ({} bytes)", d.len());
    bei32(d, o as usize) as i64
}

fn u8at(d: &[u8], o: i64) -> i64 {
    assert!(o >= 0 && (o as usize) < d.len(), "read at {o} outside the block ({} bytes)", d.len());
    d[o as usize] as i64
}

fn t(table: &HashMap<u16, u16>, k: u16) -> i64 {
    *table.get(&k).unwrap_or_else(|| panic!("RECORD_SIZE_TABLE lacks entry {k:#x}")) as i64
}

/// One section: descriptor offset, virtual offset, records, record size, descriptor count.
#[derive(Clone, Copy)]
struct Sec {
    off: i64,
    vo: i64,
    n: i64,
    rec: i64,
    cnt: i64,
}

impl Sec {
    /// `{vo + k*rec for k in range(n + 1)}` (Python `bounds`), v in set?
    fn bounds_has(&self, v: i64) -> bool {
        if self.rec == 0 {
            return v == self.vo;
        }
        let d = v - self.vo;
        d >= 0 && d % self.rec == 0 && d / self.rec <= self.n
    }
    fn end(&self) -> i64 {
        self.vo + self.n * self.rec
    }
}

/// Per-section layout from the descriptor, and where the sections end.
fn layout(d: &[u8], table: &HashMap<u16, u16>) -> ([Sec; 6], i64) {
    let base = t(table, 0x05);
    let ent: Vec<(i64, i64)> = (0..6).map(|i| (u16at(d, base + 4 * i), u16at(d, base + 4 * i + 2))).collect();
    let s3 = if u16at(d, base + t(table, 0x3F) + 0x10) == 0 { 8 } else { 4 };
    let rec = [t(table, 0x3B), t(table, 0x3A), t(table, 0x3C), s3, t(table, 0x15), t(table, 0x59)];
    let mut out = [Sec { off: 0, vo: 0, n: 0, rec: 0, cnt: 0 }; 6];
    let mut cur = t(table, 0x3D);
    for (i, &(off, cnt)) in ent.iter().enumerate() {
        let n = if cnt != 0 { if i < 3 { cnt + 1 } else { cnt } } else { 0 };
        let vo = if cnt != 0 { off } else { cur };
        out[i] = Sec { off, vo, n, rec: rec[i], cnt };
        cur = vo + n * rec[i];
    }
    (out, cur)
}

/// Failures of one decoded block, plus the legacy EU count when `legacy` is on. `ctx` is the CF=1
/// trace and the raw block (text ranges, padding).
fn check(
    d: &[u8],
    table: &HashMap<u16, u16>,
    disc: [i64; 4],
    dbrel: u16,
    ctx: Option<(&Trace, &[u8])>,
    legacy: bool,
) -> (Vec<Fail>, Option<i64>) {
    let mut fails: Vec<Fail> = Vec::new();
    let (l, end) = layout(d, table);
    let prolog = t(table, 0x3D);
    let desc = t(table, 0x05);
    let len = d.len() as i64;
    for (i, s) in l.iter().enumerate() {
        if s.cnt != 0 && !(s.off >= prolog && s.off + s.n * s.rec <= len) {
            fails.push(("desc", desc + 4 * i as i64, format!("e{i} off={} n={} rec={} len={len}", s.off, s.n, s.rec)));
        }
    }
    if !fails.is_empty() {
        return (fails, None);
    }
    let mut cur = prolog;
    for (i, s) in l.iter().enumerate() {
        if s.cnt != 0 {
            if s.off != cur {
                fails.push(("contig", desc + 4 * i as i64, format!("e{i} off={} expected {cur}", s.off)));
                return (fails, None);
            }
            cur = s.off + s.n * s.rec;
        }
    }
    let [s0, s1, s2, s3, e4, e5] = l;
    let in1 = |v: i64| s1.cnt != 0 && s1.bounds_has(v);
    let in2 = |v: i64| s2.cnt != 0 && s2.bounds_has(v);
    // s0
    let mut prev = -1;
    for k in 0..s0.n {
        let r = s0.off + k * s0.rec;
        if u8at(d, r) > 0x7F || u8at(d, r + 1) > 1 {
            fails.push(("s0_code", r, format!("code={:#x} draw={}", u8at(d, r), u8at(d, r + 1))));
        }
        let p = u16at(d, r + 2);
        if !in1(p) && !in2(p) {
            fails.push(("s0_ptr", r + 2, format!("S0[{k}] -> {p} not on S1/S2 boundary")));
        } else if p < prev {
            fails.push(("s0_ptr", r + 2, format!("S0[{k}] -> {p} < previous {prev}")));
        }
        prev = p;
    }
    // s3_ptr
    let mut seq: Vec<i64> = Vec::new();
    for s in [s1, s2] {
        if s.cnt != 0 {
            seq.extend((0..s.n).map(|k| s.off + k * s.rec + 2));
        }
    }
    if !seq.is_empty() {
        let vals: Vec<i64> = seq.iter().map(|&o| u16at(d, o)).collect();
        if let Some((&o, &p)) = seq.iter().zip(&vals).find(|(_, &p)| !s3.bounds_has(p)) {
            fails.push(("s3_ptr", o, format!("-> {p} not on S3 boundary [{}, {}]", s3.vo, s3.end())));
        } else {
            if let Some(j) = (0..vals.len() - 1).find(|&j| vals[j] > vals[j + 1]) {
                fails.push(("s3_ptr", seq[j + 1], format!("{} < previous {}", vals[j + 1], vals[j])));
            }
            if vals[0] != s3.vo {
                fails.push(("s3_ptr", seq[0], format!("first {} != S3 start {}", vals[0], s3.vo)));
            }
            if vals[vals.len() - 1] != s3.end() {
                fails.push(("s3_ptr", seq[seq.len() - 1], format!("last {} != S3 end {}", vals[vals.len() - 1], s3.end())));
            }
        }
    }
    // s3_geo
    let (bx0, by0, bx1, by1) = (i32at(d, 0x20), i32at(d, 0x24), i32at(d, 0x28), i32at(d, 0x2C));
    if s3.cnt != 0 {
        if s3.rec == 4 {
            let sh = u16at(d, 0x32);
            let shl = |v: i64| -> i128 { if v == 0 { 0 } else if sh > 100 { i128::MAX } else { (v as i128) << sh } };
            for k in 0..s3.n {
                let r = s3.off + 4 * k;
                let (x, y) = (u16at(d, r), u16at(d, r + 2));
                if shl(x) > (bx1 - bx0) as i128 || shl(y) > (by1 - by0) as i128 {
                    fails.push(("s3_geo", r, format!("S3[{k}] ({x},{y})<<{sh} outside bbox {}x{}", bx1 - bx0, by1 - by0)));
                    break;
                }
            }
        } else {
            for k in 0..s3.n {
                let r = s3.off + 8 * k;
                let (x, y) = (i32at(d, r), i32at(d, r + 4));
                if !(disc[0] <= x && x <= disc[2] && disc[1] <= y && y <= disc[3]) {
                    fails.push(("s3_geo", r, format!("S3[{k}] ({x},{y}) outside disc range")));
                    break;
                }
            }
        }
    }
    // s1_xy + legacy
    let k_scale = 2_000_000_000f64 / 360f64;
    let leg = [(10.0 * k_scale) as i64, (80.0 * k_scale) as i64, (25.0 * k_scale) as i64, (75.0 * k_scale) as i64];
    let mut legacy_bad = 0;
    for k in 0..s1.n {
        let r = s1.off + k * s1.rec;
        let (x, y) = (i32at(d, r + 8), i32at(d, r + 12));
        if k == s1.n - 1 {
            if (x, y) != (0, 0) {
                fails.push(("s1_xy", r + 8, format!("terminator S1[{k}] X,Y = {x},{y}")));
            }
            continue;
        }
        if !(disc[0] <= x && x <= disc[2] && disc[1] <= y && y <= disc[3]) {
            fails.push(("s1_xy", r + 8, format!("S1[{k}] X,Y = {x},{y} outside disc range")));
        }
        let (ux, uy) = (x as i32 as u32 as i64, y as i32 as u32 as i64);
        if legacy && !(leg[0] <= ux && ux <= leg[1] && leg[2] <= uy && uy <= leg[3]) {
            legacy_bad += 1;
        }
    }
    // names
    let string_start = |p: i64| p == end || (end < p && p < len && d[(p - 1) as usize] == 0);
    for (name, s) in [("S1", s1), ("S2", s2)] {
        for k in 0..s.n {
            let r = s.off + k * s.rec;
            let p = u16at(d, r);
            if k == s.n - 1 {
                if p != 0 {
                    fails.push(("names", r, format!("terminator {name}[{k}] +0 = {p}")));
                }
            } else if p != 0 && !string_start(p) {
                fails.push(("names", r, format!("{name}[{k}] +0 = {p} not a string start (sections end {end})")));
            }
        }
    }
    for k in 0..e5.n {
        let r = e5.off + 4 * k;
        let p = u16at(d, r);
        if !string_start(p) {
            fails.push(("names", r, format!("e5[{k}] +0 = {p} not a string start (sections end {end})")));
        }
    }
    // passes
    if dbrel >= 20 {
        for k in 0..s1.n {
            let r = s1.off + k * s1.rec;
            if u16at(d, r + 0x10) != 0 {
                fails.push(("p14_s1", r + 0x10, format!("S1[{k}] +0x10 = {}", u16at(d, r + 0x10))));
            }
        }
        for k in 0..s2.n {
            let r = s2.off + k * s2.rec;
            if !e4.bounds_has(u16at(d, r + 8)) {
                fails.push(("p14_s2", r + 8, format!("S2[{k}] +8 = {} not on e4 boundary", u16at(d, r + 8))));
            }
        }
    }
    if dbrel >= 23 {
        for (name, s, fo) in [("S1", s1, 0x12), ("S2", s2, 0x0C)] {
            for k in 0..s.n {
                let r = s.off + k * s.rec;
                let v = u16at(d, r + fo);
                if !(e5.bounds_has(v) || v == NULL_E5) {
                    fails.push(("p17", r + fo, format!("{name}[{k}] +{fo:#x} = {v} not on e5 boundary")));
                }
            }
        }
    }
    // s2_e
    if s2.cnt != 0 {
        let vals: Vec<i64> = (0..s2.n).map(|k| u16at(d, s2.off + k * s2.rec + 0x0E)).collect();
        if vals[vals.len() - 1] != 0 {
            fails.push(("s2_e", s2.off + (s2.n - 1) * s2.rec + 0x0E, format!("terminator +0x0e = {}", vals[vals.len() - 1])));
        }
        for k in 1..(s2.n - 1).max(1) {
            let k = k as usize;
            if vals[k] == 0 && vals[k - 1] != 0 {
                fails.push(("s2_e", s2.off + k as i64 * s2.rec + 0x0E, format!("S2[{k}] +0x0e changes {} -> 0", vals[k - 1])));
                break;
            }
        }
    }
    // CF=1 only
    if let Some((tr, raw)) = ctx {
        for &(s, e) in &tr.texts {
            let (s, e) = (s as i64, e as i64);
            if (s, e) != (0, 0) && !(end <= s && s <= e && e < len) {
                fails.push(("text", -1, format!("dec_text range ({s}, {e}), sections end {end}, len {len}")));
            }
        }
        let base = tr.bits_base.expect("CF=1 decoder never started the bit reader") as i64;
        let total = (raw.len() as i64 - base) * 8;
        let pos = tr.bits_pos as i64;
        if pos > total {
            fails.push(("pad", raw.len() as i64, format!("read {} bits past the block", pos - total)));
        } else {
            for i in pos..total {
                if (raw[(base + (i >> 3)) as usize] >> (7 - (i & 7))) & 1 != 0 {
                    fails.push((
                        "pad",
                        base + (i >> 3),
                        format!("non-zero bit {} bits after the last read ({} left)", i - pos, total - pos),
                    ));
                    break;
                }
            }
        }
    }
    (fails, legacy.then_some(legacy_bad))
}

/// Decode one block the way the Python driver does and run the oracle on it.
fn check_block(
    disc: &Disc,
    table: &HashMap<u16, u16>,
    range: [i64; 4],
    dbrel: u16,
    subrel: u16,
    item: (u32, u16, u8, u32),
    legacy: bool,
) -> (Vec<Fail>, Option<i64>) {
    let (sector, _ty, cf, len) = item;
    let raw = disc.raw(sector as usize, len as usize);
    let run = |d: &[u8], ctx: Option<(&Trace, &[u8])>| check(d, table, range, dbrel, ctx, legacy);
    let res = match cf {
        0 => quietly(|| run(raw, None)),
        2 => {
            let mut body = Vec::new();
            if !inflate(raw, &mut body) {
                return (vec![("decode", -1, "zlib error".to_string())], None);
            }
            let mut d = raw[..8].to_vec();
            d.extend_from_slice(&body);
            quietly(|| run(&d, None))
        }
        _ => match quietly(|| cf1::decode_traced(raw, table, dbrel, subrel)) {
            Err(()) => return (vec![("decode", -1, "decoder error".to_string())], None),
            Ok((d, tr)) => quietly(|| run(&d, Some((&tr, raw)))),
        },
    };
    res.unwrap_or_else(|()| (vec![("check", -1, "oracle crashed (read outside the block)".to_string())], None))
}

/// Union of the bboxes of every block of the six types.
fn disc_range(disc: &Disc, blocks: &[(u32, u16, u8, u32)]) -> [i64; 4] {
    let mut r = [1i64 << 40, 1 << 40, -(1 << 40), -(1 << 40)];
    for &(s, _t, cf, len) in blocks {
        let raw = disc.raw(s as usize, if cf == 2 { len as usize } else { 1 });
        let b = if cf == 2 {
            let mut body = Vec::new();
            assert!(inflate(raw, &mut body), "zlib error in block {s}");
            let mut d = raw[..8].to_vec();
            d.extend_from_slice(&body);
            [i32at(&d, 0x20), i32at(&d, 0x24), i32at(&d, 0x28), i32at(&d, 0x2C)]
        } else {
            [i32at(raw, 0x20), i32at(raw, 0x24), i32at(raw, 0x28), i32at(raw, 0x2C)]
        };
        r = [r[0].min(b[0]), r[1].min(b[1]), r[2].max(b[2]), r[3].max(b[3])];
    }
    r
}

#[derive(Default)]
struct Tally {
    total: usize,
    pass: usize,
    fail: usize,
    legacy_bad: usize,
    checks: BTreeMap<&'static str, usize>,
    examples: BTreeMap<&'static str, Vec<(u32, i64, String)>>,
}

impl Tally {
    fn add(&mut self, sector: u32, fails: &[Fail], leg: Option<i64>, max_examples: usize) {
        self.total += 1;
        if fails.is_empty() {
            self.pass += 1;
        } else {
            self.fail += 1;
        }
        if leg.is_some_and(|n| n > 0) {
            self.legacy_bad += 1;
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
    let mut failed = crate::expect::Counts::new();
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
        let mut allb: Vec<(u32, u16, u8, u32)> = Vec::new();
        disc.walk_strict(|v, h| {
            if TYPES.contains(&h.btype) {
                allb.push((v as u32, h.btype, h.cf, h.bid & 0xFF));
            }
        });
        let range = disc_range(&disc, &allb);
        let todo: Vec<_> = allb.iter().copied().filter(|b| o.types.contains(&b.1) && o.cfs.contains(&b.2)).collect();
        let subrel = o.subrel.or_else(|| o.cfs.contains(&1).then(|| calibrate(&disc, &table, dbrel, sb_subrel)));
        let sub_txt = subrel.map_or("None".to_string(), |s| s.to_string());
        println!(
            "\n### {path}  DB-REL {dbrel}  subrel {sub_txt}  disc range X {}..{} Y {}..{}",
            range[0], range[2], range[1], range[3]
        );
        let mut tallies: BTreeMap<(u16, u8), Tally> = BTreeMap::new();
        for item in todo {
            let (fails, leg) = check_block(&disc, &table, range, dbrel, subrel.unwrap_or(sb_subrel), item, o.legacy);
            tallies.entry((item.1, item.2)).or_default().add(item.0, &fails, leg, o.examples);
        }
        println!(
            "{:>5} {:>2} {:>6} {:>6} {:>6}{}",
            "type", "CF", "total", "pass", "fail", if o.legacy { "  legacy_eu_fail" } else { "" }
        );
        for &ty in &o.types {
            for &cf in &o.cfs {
                let Some(tl) = tallies.get(&(ty, cf)) else { continue };
                let mut line = format!("{:>5} {cf:>2} {:>6} {:>6} {:>6}", format!("{ty:#x}"), tl.total, tl.pass, tl.fail);
                if o.legacy {
                    line += &format!("  {:>6}", tl.legacy_bad);
                }
                println!("{line}");
                for (name, n) in &tl.checks {
                    *failed.entry(name.to_string()).or_default() += *n as i64;
                    println!("        {name:<8} {n:>6} blocks");
                    for (s, off, det) in &tl.examples[name] {
                        println!("            e.g. sector {s} byte {off}: {det}");
                    }
                }
            }
        }
    }
    crate::expect::verdict(&failed, &o.expect)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn type_list_parses_hex_and_decimal() {
        assert_eq!(parse_types("0x14,0x1c").unwrap(), BTreeSet::from([0x14, 0x1C]));
        assert_eq!(parse_types("20").unwrap(), BTreeSet::from([20]));
        assert!(parse_types("zz").is_err());
    }

    /// Replays `tests/scale_oracle_fixture.py`: every failure (name, offset, detail) must equal the
    /// Python oracle's; a case where the Python raised must come back as the one `check` failure.
    #[test]
    #[ignore = "needs SCALE_FIXTURE=<json from tests/scale_oracle_fixture.py>"]
    fn matches_python_on_mutated_blocks() {
        let path = std::env::var("SCALE_FIXTURE").expect("SCALE_FIXTURE");
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let table: HashMap<u16, u16> =
            v["table"].as_object().unwrap().iter().map(|(k, x)| (k.parse().unwrap(), x.as_u64().unwrap() as u16)).collect();
        let disc: Vec<i64> = v["disc"].as_array().unwrap().iter().map(|x| x.as_i64().unwrap()).collect();
        let disc = [disc[0], disc[1], disc[2], disc[3]];
        let dbrel = v["dbrel"].as_u64().unwrap() as u16;
        let (mut with_fails, mut crashed) = (0, 0);
        let cases = v["cases"].as_array().unwrap();
        for (i, c) in cases.iter().enumerate() {
            let d: Vec<u8> = (0..c["d"].as_str().unwrap().len() / 2)
                .map(|k| u8::from_str_radix(&c["d"].as_str().unwrap()[2 * k..2 * k + 2], 16).unwrap())
                .collect();
            let got = quietly(|| check(&d, &table, disc, dbrel, None, true));
            match c["fails"].as_array() {
                None => {
                    crashed += 1;
                    assert!(got.is_err(), "case {i}: the Python raised but the Rust returned {:?}", got.map(|g| g.0));
                }
                Some(exp) => {
                    let (fails, legacy) = got.unwrap_or_else(|()| panic!("case {i}: the Rust crashed, the Python did not"));
                    let exp: Vec<(String, i64, String)> =
                        exp.iter().map(|f| (f[0].as_str().unwrap().into(), f[1].as_i64().unwrap(), f[2].as_str().unwrap().into())).collect();
                    let got: Vec<(String, i64, String)> = fails.iter().map(|f| (f.0.to_string(), f.1, f.2.clone())).collect();
                    assert_eq!(got, exp, "case {i}");
                    assert_eq!(legacy, c["legacy"].as_i64(), "case {i}: legacy count");
                    with_fails += !exp.is_empty() as usize;
                }
            }
        }
        eprintln!("{} cases, {with_fails} with failures, {crashed} where the Python raised", cases.len());
    }

    #[test]
    fn bounds_include_one_past_the_end() {
        let s = Sec { off: 10, vo: 10, n: 3, rec: 4, cnt: 3 };
        assert!(s.bounds_has(10) && s.bounds_has(22));
        assert!(!s.bounds_has(23) && !s.bounds_has(26) && !s.bounds_has(9));
    }
}
