//! Structural oracle for BLOCK_TYPE 0x00 (street-level tile): port of `check()` in
//! tools/verify/oracle_type00.py. Independent of the CF=1 decoder: it reads the section layout
//! from the block's descriptor and the RECORD_SIZE_TABLE and checks the decoded bytes.
use crate::cf1::Trace;
use std::collections::HashMap;

/// section -> RECORD_SIZE_TABLE index of its record size (S8 has none in 0x00), in Python's dict order
const REC: [(usize, u16); 14] = [
    (0, 0x40), (1, 0x40), (2, 0x40), (3, 0x12), (4, 0x08), (5, 0x10), (6, 0x06), (7, 0x0C),
    (9, 0x0F), (10, 0x14), (11, 0x13), (12, 0x15), (13, 0x4C), (14, 0x59),
];

pub type Fail = (&'static str, i64, String);

fn u16at(d: &[u8], o: i64) -> i64 {
    assert!(o >= 0 && (o as usize) + 2 <= d.len(), "read at {o} outside the block ({} bytes)", d.len());
    u16::from_be_bytes([d[o as usize], d[o as usize + 1]]) as i64
}

#[derive(Clone, Copy)]
struct Sec {
    vo: i64,
    n: i64,
    rec: i64,
    cnt: i64,
}

impl Sec {
    /// Membership in {vo + k*rec for k in range(n + end_too)}.
    fn has(&self, v: i64, end_too: bool) -> bool {
        let m = self.n + end_too as i64;
        if m <= 0 {
            return false;
        }
        if self.rec == 0 {
            return v == self.vo;
        }
        let d = v - self.vo;
        d >= 0 && d % self.rec == 0 && d / self.rec < m
    }
    fn end(&self) -> i64 {
        self.vo + self.n * self.rec
    }
}

fn t(table: &HashMap<u16, u16>, k: u16) -> i64 {
    *table.get(&k).unwrap_or_else(|| panic!("RECORD_SIZE_TABLE lacks entry {k:#x}")) as i64
}

/// ({section: layout}, end of the sections, entries)
fn layout(d: &[u8], table: &HashMap<u16, u16>) -> (Vec<(i64, i64)>, HashMap<usize, Sec>, i64) {
    let ent: Vec<(i64, i64)> = (0..15).map(|i| (u16at(d, t(table, 0x05) + 4 * i), u16at(d, t(table, 0x05) + 4 * i + 2))).collect();
    let mut cur = t(table, 0x0B);
    let mut out = HashMap::new();
    for (i, key) in REC {
        let (off, cnt) = ent[i as usize];
        let n = if cnt != 0 { cnt + (i == 3 || i == 4) as i64 } else { 0 };
        let vo = if cnt != 0 { off } else { cur };
        let rec = t(table, key);
        out.insert(i, Sec { vo, n, rec, cnt });
        cur = (vo + n * rec + 3) & !3;
    }
    (ent, out, cur)
}

/// List of (check, byte offset, detail) failures for one decoded block. `trace` + `raw` enable
/// the CF=1-only checks (text ranges, padding).
pub fn check(d: &[u8], table: &HashMap<u16, u16>, trace: Option<(&Trace, &[u8])>, pad_zero: bool) -> Vec<Fail> {
    let mut fails: Vec<Fail> = Vec::new();
    let (ent, l, end) = layout(d, table);
    let dlen = d.len() as i64;
    let desc = t(table, 0x05);
    if ent[8].1 != 0 {
        fails.push(("desc", desc + 32, format!("e8 count {}", ent[8].1)));
    }
    for (i, _) in REC {
        let s = l[&i];
        if s.cnt != 0 && s.vo + s.n * s.rec > dlen {
            fails.push(("desc", desc + 4 * i as i64, format!("e{i} off={} n={} rec={} len={dlen}", s.vo, s.n, s.rec)));
        }
    }
    if end > dlen {
        fails.push(("desc", -1, format!("sections end {end} > len {dlen}")));
    }
    if !fails.is_empty() {
        return fails;
    }
    // contig
    let mut cur = t(table, 0x0B);
    for (i, _) in REC {
        let s = l[&i];
        if s.cnt != 0 && s.vo != cur {
            fails.push(("contig", desc + 4 * i as i64, format!("e{i} off={} expected {cur}", s.vo)));
            return fails;
        }
        cur = (s.vo + s.n * s.rec + 3) & !3;
    }

    let s4 = l[&4];
    let tail = t(table, 0x09);
    let recs: Vec<i64> = (0..s4.n).map(|k| s4.vo + k * s4.rec).collect();
    let body: &[i64] = if recs.is_empty() { &[] } else { &recs[..recs.len() - 1] };
    // s4_node
    for &r in body {
        for f in [0i64, 2] {
            let v = u16at(d, r + f);
            if !(l[&5].has(v, false) || l[&6].has(v, false)) {
                fails.push(("s4_node", r + f, format!("S4 +{f} = {v} not a S5/S6 record")));
                break;
            }
        }
    }
    // s4_shape and s4_ptr
    for (name, f, sec) in [("s4_shape", 0x04i64, 7usize), ("s4_ptr", 0x12, 10), ("s4_ptr", 0x14, 12), ("s4_ptr", 0x16, 13), ("s4_ptr", tail + 4, 11)] {
        if recs.is_empty() {
            break;
        }
        let vals: Vec<i64> = recs.iter().map(|r| u16at(d, r + f)).collect();
        let sc = l[&sec];
        if let Some(bad) = vals.iter().position(|v| !sc.has(*v, true)) {
            fails.push((name, recs[bad] + f, format!("S4[{bad}] +{f:#x} = {} not on S{sec} boundary", vals[bad])));
        } else if vals.windows(2).any(|w| w[0] > w[1]) {
            fails.push((name, -1, format!("S4 +{f:#x} decreasing (-> S{sec})")));
        } else if vals[vals.len() - 1] != sc.end() {
            fails.push((name, recs[recs.len() - 1] + f, format!("sentinel +{f:#x} = {} != S{sec} end {}", vals[vals.len() - 1], sc.end())));
        }
    }
    // s4_next
    for &r in body {
        for f in [6i64, 8] {
            let v = u16at(d, r + f);
            if v != 0 && !s4.has(v, false) {
                fails.push(("s4_next", r + f, format!("S4 +{f} = {v} not a S4 record")));
                break;
            }
        }
    }
    // s4_name
    for &r in body {
        let v = u16at(d, r + tail);
        if !l[&2].has(v, true) {
            fails.push(("s4_name", r + tail, format!("S4 +{tail:#x} = {v} not on S2 boundary")));
            break;
        }
    }
    // s56_s4
    for sec in [5usize, 6] {
        let s = l[&sec];
        for k in 0..s.n {
            if !s4.has(u16at(d, s.vo + k * s.rec + 4), false) {
                fails.push(("s56_s4", s.vo + k * s.rec + 4, format!("S{sec}[{k}] +4 not a S4 record")));
                break;
            }
        }
    }
    // names
    let string_start = |p: i64| p == end || (end < p && p < dlen && d[p as usize - 1] == 0);
    for (sec, zero_ok) in [(2usize, true), (14, false)] {
        let s = l[&sec];
        for k in 0..s.n {
            let p = u16at(d, s.vo + k * s.rec);
            if !(zero_ok && p == 0) && !string_start(p) {
                fails.push(("names", s.vo + k * s.rec, format!("S{sec}[{k}] +0 = {p} not a string start (end {end})")));
                break;
            }
        }
    }
    // p17_s1
    let s1 = l[&1];
    for f in [6i64, 8] {
        let vals: Vec<i64> = (0..s1.n).map(|k| u16at(d, s1.vo + k * s1.rec + f)).collect();
        if !vals.is_empty() && vals[0] != 0 {
            fails.push(("p17_s1", s1.vo + f, format!("S1[0] +{f} = {}", vals[0])));
        } else if vals.iter().skip(1).any(|v| !l[&14].has(*v, true)) {
            fails.push(("p17_s1", s1.vo + f, format!("S1 +{f} not on S14 boundary")));
        } else if vals.windows(2).any(|w| w[0] > w[1]) {
            fails.push(("p17_s1", s1.vo + f, format!("S1 +{f} decreasing")));
        }
    }
    // p17_mono
    for (sec, f) in [(0usize, 4i64), (2, 6), (2, 8)] {
        let s = l[&sec];
        let vals: Vec<i64> = (0..s.n).map(|k| u16at(d, s.vo + k * s.rec + f)).collect();
        if vals.windows(2).any(|w| w[0] > w[1]) {
            fails.push(("p17_mono", s.vo + f, format!("S{sec} +{f} decreasing")));
        }
    }
    // p18
    for (k, &r) in recs.iter().enumerate() {
        let v = u16at(d, r + 0x18);
        if v & 0xFF != 0 || (k == recs.len() - 1 && v != 0) {
            fails.push(("p18", r + 0x18, format!("S4[{k}] +0x18 = {v:#06x}")));
            break;
        }
    }
    // CF=1 only
    if let Some((tr, raw)) = trace {
        for &(s, e) in &tr.texts {
            let (s, e) = (s as i64, e as i64);
            if (s, e) != (0, 0) && !(end <= s && s <= e && e < dlen) {
                fails.push(("text", -1, format!("dec_text range ({s}, {e}), sections end {end}, len {dlen}")));
            }
        }
        let base = tr.bits_base.expect("decoder never started a bit reader") as i64;
        let total = (raw.len() as i64 - base) * 8;
        let bit = |i: i64| (raw[(base + (i >> 3)) as usize] >> (7 - (i & 7))) & 1;
        let mut pos = tr.bits_pos as i64;
        let not_pad_zero = !pad_zero as i64;
        if pos > total - not_pad_zero {
            fails.push(("pad", raw.len() as i64, format!("read {} bits past the block", pos - total)));
        } else if !pad_zero && bit(pos) == 0 {
            fails.push(("pad", base + (pos >> 3), "no 1 bit after the last read".to_string()));
        } else {
            let after = tr.bits_pos as i64;
            pos += not_pad_zero;
            for i in pos..total {
                if bit(i) != 0 {
                    fails.push(("pad", base + (i >> 3), format!("non-zero bit {} bits after the last read ({} left)", i - after, total - after)));
                    break;
                }
            }
        }
    }
    fails
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> HashMap<u16, u16> {
        // minimal RECORD_SIZE_TABLE: descriptor at 8, prologue 0x40, S4 records of 0x20, S7 of 6, rest 8
        let mut t: HashMap<u16, u16> = [0x40u16, 0x12, 0x10, 0x06, 0x0F, 0x14, 0x13, 0x15, 0x4C, 0x59].iter().map(|k| (*k, 8)).collect();
        t.insert(0x05, 8);
        t.insert(0x0B, 0x40);
        t.insert(0x08, 0x20);
        t.insert(0x09, 0x1A);
        t.insert(0x0C, 6);
        t
    }

    #[test]
    fn empty_block_with_no_sections_passes() {
        let d = vec![0u8; 0x100];
        assert!(check(&d, &table(), None, false).is_empty());
    }

    #[test]
    fn nonempty_section_8_is_flagged() {
        let mut d = vec![0u8; 0x100];
        d[8 + 32 + 3] = 1; // e8 count = 1
        let f = check(&d, &table(), None, false);
        assert_eq!(f[0].0, "desc");
    }

    #[test]
    fn section_past_the_block_is_flagged() {
        let mut d = vec![0u8; 0x100];
        d[8 + 4 * 7] = 0x00;
        d[8 + 4 * 7 + 1] = 0x40; // S7 offset 0x40
        d[8 + 4 * 7 + 3] = 100; // 100 records of 6 bytes
        let f = check(&d, &table(), None, false);
        assert!(f.iter().any(|x| x.0 == "desc"));
    }

    #[test]
    fn sec_membership_includes_end_only_when_asked() {
        let s = Sec { vo: 10, n: 3, rec: 4, cnt: 3 };
        assert!(s.has(10, false) && s.has(14, false) && s.has(18, false));
        assert!(!s.has(22, false) && s.has(22, true));
        assert!(!s.has(12, true) && !s.has(6, true));
    }

    #[test]
    fn contiguity_violation_is_flagged() {
        // S0 declared at 0x44 instead of the prologue end 0x40
        let mut d = vec![0u8; 0x100];
        d[8 + 1] = 0x44;
        d[8 + 3] = 1;
        let f = check(&d, &table(), None, false);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].0, "contig");
    }
}
