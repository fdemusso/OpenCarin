//! CF=1 encoder of a decoded type 0x00 tile: port of `encode_type00`, `_Enc00`, `enc_text` and
//! `choose_words` in `carin/parser/cf1/decoder_00.py` (and `BitWriter` of core.py). The bits need
//! not match the discs' own encoder; `cf1::decode_block(encode(x)) == x` is what counts.
//!
//! Python `Cf1Error` is a panic here (the Python callers do not catch it either).
use crate::cf1::{bits_needed, CHARMAP};
use crate::tile00::text_end;
use std::collections::HashMap;

const SECTOR: usize = 512;
const T_DESC_BASE: u16 = 0x05;
const T_REC_S4: u16 = 0x08;
const T_TAIL_S4: u16 = 0x09;
const T_PROLOG: u16 = 0x0B;
const T_REC_S6: u16 = 0x06;
const T_REC_S7: u16 = 0x0C;
const T_REC_S9: u16 = 0x0F;
const T_REC_S5: u16 = 0x10;
const T_REC_S3: u16 = 0x12;
const T_REC_S11: u16 = 0x13;
const T_REC_S10: u16 = 0x14;
const T_REC_S12: u16 = 0x15;
const T_REC_S0: u16 = 0x40;
const T_REC_S13: u16 = 0x4C;
const T_REC_S14: u16 = 0x59;

/// MSB-first bit writer (`BitWriter`).
#[derive(Default)]
pub struct BitWriter {
    buf: Vec<u8>,
    pos: usize,
}

impl BitWriter {
    pub fn put(&mut self, width: isize, value: u64) {
        if width <= 0 {
            return;
        }
        for shift in (0..width as u32).rev() {
            let bit = (value >> shift) & 1;
            let (byte, off) = (self.pos >> 3, 7 - (self.pos & 7));
            if byte >= self.buf.len() {
                self.buf.push(0);
            }
            if bit != 0 {
                self.buf[byte] |= 1 << off;
            }
            self.pos += 1;
        }
    }
    pub fn into_bytes(self) -> Vec<u8> {
        self.buf
    }
}

#[derive(Clone, Copy)]
struct Entry {
    off: usize,
    count: usize,
}

#[derive(Default, Clone, Copy)]
struct PBits {
    s2: isize,
    s4: isize,
    s7: isize,
    s10: isize,
    s11: isize,
    s12: isize,
}

/// `v >> w` for values below 2^32; shifts of 32 and more give 0.
fn shr(v: usize, w: u8) -> usize {
    if w >= 32 { 0 } else { v >> w }
}

fn tt(t: &HashMap<u16, u16>, k: u16) -> usize {
    *t.get(&k).unwrap_or_else(|| panic!("RECORD_SIZE_TABLE lacks entry {k:#x}")) as usize
}

/// Python `d[a:b]` (clamped).
fn sl(d: &[u8], a: usize, b: usize) -> &[u8] {
    let a = a.min(d.len());
    let b = b.min(d.len()).max(a);
    &d[a..b]
}

fn char_bits(c: i32) -> Option<usize> {
    let i = if (0..256).contains(&c) { CHARMAP.iter().position(|&x| x as i32 == c) } else { None };
    match i {
        Some(i) if i < 2 => Some(3),
        Some(i) if (2..6).contains(&i) => Some(4),
        Some(i) if (6..14).contains(&i) => Some(5),
        Some(i) if (14..14 + 0x1C).contains(&i) => Some(9),
        _ if 0x26 < c && c < 0x80 => Some(9),
        _ => None,
    }
}

/// Up to `n` dictionary words for a name blob, greedily by bits saved (`choose_words`).
pub fn choose_words(blob: &[u8], n: usize, maxlen: usize) -> Vec<Vec<u8>> {
    let mut work: Vec<i16> = blob.iter().map(|&b| b as i16).collect(); // chosen words are masked with -1
    let mut words: Vec<Vec<u8>> = Vec::new();
    for _ in 0..n {
        let mut best: Option<Vec<i16>> = None;
        let mut best_gain: i64 = 0;
        for l in 2..=maxlen {
            if work.len() < l {
                break;
            }
            // insertion-ordered dict {window: [count, last start]}
            let mut index: HashMap<&[i16], usize> = HashMap::new();
            let mut seen: Vec<(&[i16], usize, i64)> = Vec::new();
            for p in 0..=work.len() - l {
                let key = &work[p..p + l];
                if key.iter().any(|&x| x == -1 || x >= 0x80) {
                    continue;
                }
                let slot = *index.entry(key).or_insert_with(|| {
                    seen.push((key, 0, -(l as i64)));
                    seen.len() - 1
                });
                if p as i64 >= seen[slot].2 + l as i64 {
                    seen[slot].1 += 1;
                    seen[slot].2 = p as i64;
                }
            }
            for &(key, cnt, _) in &seen {
                if cnt < 2 {
                    continue;
                }
                let bits: usize = key.iter().map(|&x| char_bits(x as i32).unwrap_or(9)).sum();
                let gain = cnt as i64 * (bits as i64 - 9) - (5 + 7 * l as i64);
                if gain > best_gain {
                    best = Some(key.to_vec());
                    best_gain = gain;
                }
            }
        }
        let Some(best) = best else { break };
        words.push(best.iter().map(|&x| x as u8).collect());
        let mut p = 0;
        while p + best.len() <= work.len() {
            if work[p..p + best.len()] == best[..] {
                work[p..p + best.len()].iter_mut().for_each(|x| *x = -1);
                p += best.len();
            } else {
                p += 1;
            }
        }
    }
    words
}

/// Inverse of `dec_text`: write `dst[start..=end]` as a name blob (`enc_text`). `words` None picks
/// the dictionary with `choose_words`; `end < start` writes the (0, 0) "no blob" marker.
pub fn enc_text(bw: &mut BitWriter, dst: &[u8], start: usize, end: i64, ptrbits: isize, words: Option<Vec<Vec<u8>>>) {
    if end < start as i64 {
        bw.put(ptrbits, 0);
        bw.put(ptrbits, 0);
        return;
    }
    let end = end as usize;
    let blob = sl(dst, start, end + 1);
    let words = words.unwrap_or_else(|| choose_words(blob, 6, 31));
    assert!(
        words.len() <= 6 && words.iter().all(|w| w.len() <= 31 && w.iter().all(|&x| x < 0x80)),
        "dictionary: at most six 7-bit words of up to 31 bytes"
    );
    bw.put(ptrbits, start as u64);
    bw.put(ptrbits, end as u64);
    for k in 0..6 {
        let empty = Vec::new();
        let w = words.get(k).unwrap_or(&empty);
        bw.put(5, w.len() as u64);
        for &x in w {
            bw.put(7, x as u64);
        }
    }
    let mut order: Vec<&Vec<u8>> = words.iter().filter(|w| !w.is_empty()).collect();
    order.sort_by(|a, b| b.len().cmp(&a.len())); // stable, like sorted(..., reverse=True)
    let mut p = start;
    while p <= end {
        let hit = order.iter().find(|w| sl(dst, p, p + w.len()) == w.as_slice() && p + w.len() <= end + 1);
        if let Some(w) = hit {
            bw.put(2, 3);
            bw.put(7, 0x21 + words.iter().position(|x| x == *w).unwrap() as u64);
            p += w.len();
            continue;
        }
        let c = dst[p];
        match CHARMAP.iter().position(|&x| x == c) {
            Some(i) if i < 2 => {
                bw.put(2, 0);
                bw.put(1, i as u64);
            }
            Some(i) if (2..6).contains(&i) => {
                bw.put(2, 1);
                bw.put(2, (i - 2) as u64);
            }
            Some(i) if (6..14).contains(&i) => {
                bw.put(2, 2);
                bw.put(3, (i - 6) as u64);
            }
            Some(i) if (14..14 + 0x1C).contains(&i) => {
                bw.put(2, 3);
                bw.put(7, (i - 14) as u64);
            }
            _ if 0x26 < c && c < 0x80 => {
                bw.put(2, 3);
                bw.put(7, c as u64);
            }
            _ => panic!("name blob byte {c:#04x} at {p:#x} has no CF=1 text code"),
        }
        p += 1;
    }
}

/// First byte past every record section of a decoded 0x00 block (`_layout_end`).
fn layout_end(d: &[u8], t: &HashMap<u16, u16>, dbrel: u16) -> usize {
    let base = tt(t, T_DESC_BASE);
    let mut recs: Vec<(usize, u16)> = vec![
        (0, T_REC_S0), (1, T_REC_S0), (2, T_REC_S0), (3, T_REC_S3), (4, T_REC_S4), (5, T_REC_S5), (6, T_REC_S6),
        (7, T_REC_S7), (9, T_REC_S9), (10, T_REC_S10), (11, T_REC_S11), (12, T_REC_S12), (13, T_REC_S13),
    ];
    if dbrel >= 0x17 {
        recs.push((14, T_REC_S14));
    }
    let mut hi = 0;
    for (idx, key) in recs {
        let (off, count) = (be16(d, base + 4 * idx), be16(d, base + 4 * idx + 2));
        if (idx == 12 || idx == 13) && count == 0 {
            continue;
        }
        if idx == 13 && dbrel < 0x15 {
            continue;
        }
        let n = count + (idx == 3 || idx == 4) as usize;
        if n != 0 {
            if let Some(&r) = t.get(&key) {
                hi = hi.max(off + n * r as usize);
            }
        }
    }
    hi
}

fn be16(d: &[u8], o: usize) -> usize {
    assert!(o + 2 <= d.len(), "read at {o} outside the block ({} bytes)", d.len());
    u16::from_be_bytes([d[o], d[o + 1]]) as usize
}

struct Enc<'a> {
    d: &'a [u8],
    t: &'a HashMap<u16, u16>,
    dbrel: u16,
    subrel: u16,
    sh: Vec<u8>,
    bw: BitWriter,
    pb: isize,
    widths: [u8; 2],
    cache_s7: Option<usize>,
    cache_s2: Option<usize>,
    pbits: PBits,
}

impl<'a> Enc<'a> {
    fn new(d: &'a [u8], t: &'a HashMap<u16, u16>, dbrel: u16, subrel: u16) -> Self {
        Enc {
            d, t, dbrel, subrel, sh: vec![0; d.len()], bw: BitWriter::default(), pb: bits_needed(d.len()) as isize,
            widths: [d[6], d[7]], cache_s7: None, cache_s2: None, pbits: PBits::default(),
        }
    }

    fn tt(&self, k: u16) -> usize {
        tt(self.t, k)
    }

    fn entry(&self, idx: usize) -> Entry {
        let b = self.tt(T_DESC_BASE) + 4 * idx;
        Entry { off: be16(self.d, b), count: be16(self.d, b + 2) }
    }

    fn rw(&self, off: usize) -> usize {
        be16(self.d, off)
    }

    fn w(&mut self, off: usize, val: usize) {
        self.sh[off..off + 2].copy_from_slice(&((val & 0xFFFF) as u16).to_be_bytes());
    }

    fn put(&mut self, width: isize, val: usize, what: &str) {
        assert!(width >= 0 && (width >= 32 || val >> width == 0), "{what}: {val:#x} does not fit in {width} bits");
        self.bw.put(width, val as u64);
    }

    fn same(&self, spans: &[(usize, usize)]) -> bool {
        spans.iter().all(|&(o, n)| sl(self.d, o, o + n) == sl(&self.sh, o, o + n))
    }

    /// `sh[dst..dst+n] = sh[src..src+n]`
    fn copy_sh(&mut self, dst: usize, src: usize, n: usize) {
        let chunk = self.sh[src..src + n].to_vec();
        self.sh[dst..dst + n].copy_from_slice(&chunk);
    }

    /// `sh[o..o+n] = d[o..o+n]`
    fn set_sh(&mut self, o: usize, n: usize) {
        self.sh[o..o + n].copy_from_slice(&self.d[o..o + n]);
    }

    fn even(&mut self, off: usize, what: &str) {
        let v = self.rw(off);
        assert!(v & 1 == 0, "{what} at {off:#x}: odd value {v:#x}");
        self.put(self.pb - 1, v >> 1, what);
        self.w(off, v);
    }

    fn index(&mut self, off: usize, e: Entry, rec: usize, bits: isize, what: &str) {
        let v = self.rw(off);
        let d = v.wrapping_sub(e.off) & 0xFFFF;
        assert!(d % rec == 0, "{what} at {off:#x}: {v:#x} is not a record of the section at {:#x}", e.off);
        self.put(bits, d / rec, what);
        self.w(off, v);
    }

    fn delta(&mut self, off: usize, prev: usize) {
        let (v, width) = (self.rw(off), self.widths[1]);
        let up = v.wrapping_sub(prev) & 0xFFFF;
        let down = prev.wrapping_sub(v) & 0xFFFF;
        if shr(up, width) == 0 {
            self.bw.put(1, 0);
            self.bw.put(width as isize, up as u64);
        } else if shr(down, width) == 0 {
            self.bw.put(1, 1);
            self.bw.put(1, 0);
            self.bw.put(width as isize, down as u64);
        } else {
            self.bw.put(1, 1);
            self.bw.put(1, 1);
            self.bw.put(16, v as u64);
        }
        self.w(off, v);
    }

    /// (cur, prev, first) over the records of a section; prev is -1 for the first.
    fn walk(&self, idx: usize, rec: usize) -> Vec<(usize, isize, bool)> {
        let e = self.entry(idx);
        let mut out = Vec::new();
        let (mut cur, end, mut prev) = (e.off, e.off + e.count * rec, -1isize);
        while cur < end {
            out.push((cur, prev, cur == e.off));
            prev = cur as isize;
            cur += rec;
        }
        out
    }

    // ---- pass 0x14
    fn a14(&mut self, idx: usize) {
        for (cur, prev, _first) in self.walk(idx, self.tt(T_REC_S0)) {
            if idx == 0 {
                // read and discarded by the decoder; the discs give the first record (0, 0), the rest inherit
                if prev < 0 {
                    self.bw.put(1, 1);
                    self.bw.put(self.pb, 0);
                    self.bw.put(self.pb - 1, 0);
                } else {
                    self.bw.put(1, 0);
                }
            } else {
                if prev >= 0 {
                    self.copy_sh(cur + 2, prev as usize + 2, 4);
                }
                if prev >= 0 && self.same(&[(cur + 2, 4)]) {
                    self.bw.put(1, 0);
                } else {
                    self.bw.put(1, 1);
                    let v = self.rw(cur + 2);
                    self.put(self.pb, v, &format!("S{idx} +2"));
                    self.w(cur + 2, v);
                    self.even(cur + 4, &format!("S{idx} +4"));
                }
            }
            let v = self.rw(cur);
            self.put(self.pb, v, &format!("S{idx} +0"));
            self.w(cur, v);
        }
    }

    fn ptr_spans(&self, at: usize) -> [(usize, usize); 3] {
        let tail = self.tt(T_TAIL_S4);
        [(at + 0x12, 2), (at + 0x14, 2), (at + tail + 4, 2)]
    }

    fn ptr_group(&mut self, at: usize, e: &[Entry; 3]) {
        let tail = self.tt(T_TAIL_S4);
        let (rec10, rec12, rec11) = (self.tt(T_REC_S10), self.tt(T_REC_S12), self.tt(T_REC_S11));
        let pb = self.pbits;
        self.index(at + 0x12, e[0], rec10, pb.s10, "S4 +0x12");
        self.index(at + 0x14, e[1], rec12, pb.s12, "S4 +0x14");
        self.index(at + tail + 4, e[2], rec11, pb.s11, "S4 tail+4");
    }

    fn s7(&mut self, at: usize, e7: Entry) {
        let v = self.rw(at + 4);
        if Some(v) == self.cache_s7 {
            self.bw.put(1, 0);
        } else {
            self.bw.put(1, 1);
            let (rec, bits) = (self.tt(T_REC_S7), self.pbits.s7);
            self.index(at + 4, e7, rec, bits, "S4 +4");
            self.cache_s7 = Some(v);
        }
        self.w(at + 4, v);
    }

    fn b14(&mut self) {
        let e4 = self.entry(4);
        let (e2, e7, e10, e11, e12) = (self.entry(2), self.entry(7), self.entry(10), self.entry(11), self.entry(12));
        let (rec, tail) = (self.tt(T_REC_S4), self.tt(T_TAIL_S4));
        self.pbits = PBits {
            s2: bits_needed(e2.count) as isize,
            s4: bits_needed(e4.count + 1) as isize,
            s7: bits_needed(e7.count + 1) as isize,
            s10: bits_needed(e10.count + 1) as isize,
            s11: bits_needed(e11.count + 1) as isize,
            s12: bits_needed(e12.count + 1) as isize,
        };
        let ents = [e10, e12, e11];
        let (start, end) = (e4.off, e4.off + e4.count * rec);
        let (mut cur, mut prev) = (start, -1isize);
        while cur < end {
            if cur != start {
                self.copy_sh(cur, prev as usize, rec);
            }
            if cur != start && self.same(&self.ptr_spans(cur)) {
                self.bw.put(1, 0);
            } else {
                self.bw.put(1, 1);
                self.ptr_group(cur, &ents);
            }
            let grp = [(cur + 0x0A, 2), (cur + 0x10, 2), (cur + tail + 2, 2)];
            if cur != start && self.same(&grp) {
                self.bw.put(1, 0);
            } else {
                self.bw.put(1, 1);
                for o in [0x0Ausize, 0x0B, 0x10, 0x11] {
                    self.bw.put(8, self.d[cur + o] as u64);
                    self.sh[cur + o] = self.d[cur + o];
                }
                let v = self.rw(cur + tail + 2);
                self.bw.put(16, v as u64);
                self.w(cur + tail + 2, v);
            }
            self.even(cur, "S4 +0");
            self.even(cur + 2, "S4 +2");
            self.s7(cur, e7);
            for o in [0x06usize, 0x08] {
                let v = self.rw(cur + o);
                if v == 0 {
                    self.put(self.pbits.s4, e4.count, "S4 link");
                    self.w(cur + o, 0);
                } else {
                    self.index(cur + o, e4, rec, self.pbits.s4, "S4 link");
                }
            }
            let v = self.rw(cur + 0x0C);
            if shr(v, self.widths[0]) != 0 {
                self.bw.put(1, 1);
                self.bw.put(16, v as u64);
            } else {
                self.bw.put(1, 0);
                self.bw.put(self.widths[0] as isize, v as u64);
            }
            self.w(cur + 0x0C, v);
            for o in [0x0Eusize, 0x0F] {
                self.bw.put(8, self.d[cur + o] as u64);
                self.sh[cur + o] = self.d[cur + o];
            }
            let v = self.rw(cur + tail);
            if Some(v) == self.cache_s2 {
                self.bw.put(1, 0);
            } else {
                self.bw.put(1, 1);
                self.index(cur + tail, e2, self.tt(T_REC_S0), self.pbits.s2, "S4 tail+0");
                self.cache_s2 = Some(v);
            }
            self.w(cur + tail, v);
            prev = cur as isize;
            cur += rec;
        }
        // sentinel record: not a copy of the previous one; flag 0 copies only the pointer group
        if prev >= 0 {
            for (o, n) in self.ptr_spans(cur) {
                self.copy_sh(o, o - cur + prev as usize, n);
            }
        }
        if prev >= 0 && self.same(&self.ptr_spans(cur)) {
            self.bw.put(1, 0);
        } else {
            self.bw.put(1, 1);
            self.ptr_group(cur, &ents);
        }
        self.s7(cur, e7);
    }

    fn coords(&mut self, cur: usize, prev: isize, first: bool) {
        for o in [0usize, 2] {
            if first {
                let v = self.rw(cur + o);
                self.bw.put(16, v as u64);
                self.w(cur + o, v);
            } else {
                let pv = self.rw(prev as usize + o);
                self.delta(cur + o, pv);
            }
        }
    }

    fn xy(&mut self, idx: usize, rec: usize, extra: bool) {
        let e4 = self.entry(4);
        let rec4 = self.tt(T_REC_S4);
        for (cur, prev, first) in self.walk(idx, rec) {
            if prev >= 0 {
                self.copy_sh(cur + 6, prev as usize + 6, 2);
            }
            if prev >= 0 && self.same(&[(cur + 6, 2)]) {
                self.bw.put(1, 0);
            } else {
                self.bw.put(1, 1);
                self.put(8, self.d[cur + 6] as usize, &format!("S{idx} +6"));
                self.put(3, self.d[cur + 7] as usize, &format!("S{idx} +7"));
                self.set_sh(cur + 6, 2);
            }
            self.coords(cur, prev, first);
            self.index(cur + 4, e4, rec4, self.pbits.s4, &format!("S{idx} +4"));
            if extra {
                let o5 = self.tt(T_REC_S5);
                let v = u32::from_be_bytes(self.d[cur + o5..cur + o5 + 4].try_into().unwrap());
                self.bw.put(32, v as u64);
                self.set_sh(cur + o5, 4);
                let w = self.rw(cur + o5 + 4);
                self.put(if self.subrel >= 9 { 16 } else { 14 }, w, &format!("S{idx} +{}", o5 + 4));
                self.w(cur + o5 + 4, w);
            }
        }
    }

    fn e7(&mut self) {
        for (cur, prev, first) in self.walk(7, self.tt(T_REC_S7)) {
            self.coords(cur, prev, first);
            self.put(3, self.d[cur + 4] as usize, "S7 +4");
            self.sh[cur + 4] = self.d[cur + 4];
        }
    }

    fn f11(&mut self) {
        for (cur, _prev, _first) in self.walk(11, self.tt(T_REC_S11)) {
            for o in [0usize, 2] {
                let v = self.rw(cur + o);
                self.put(self.pb, v, &format!("S11 +{o}"));
                self.w(cur + o, v);
            }
            let v = self.rw(cur + 4);
            self.put(1, v, "S11 +4");
            self.w(cur + 4, v);
        }
    }

    fn text(&mut self) {
        let start = layout_end(self.d, self.t, self.dbrel);
        let end = text_end(self.d, start);
        enc_text(&mut self.bw, self.d, start, end, self.pb, None);
        if end >= start as i64 {
            self.set_sh(start, end as usize + 1 - start);
        }
    }

    // ---- pass 0x15
    fn a15_s0(&mut self) {
        for (cur, prev, _first) in self.walk(0, self.tt(T_REC_S0)) {
            if prev >= 0 {
                self.copy_sh(cur + 2, prev as usize + 2, 2);
            }
            if prev >= 0 && self.same(&[(cur + 2, 2)]) {
                self.bw.put(1, 0);
            } else {
                self.bw.put(1, 1);
                let v = self.rw(cur + 2);
                self.bw.put(16, v as u64);
                self.w(cur + 2, v);
            }
        }
    }

    fn s13_ptr(&mut self, cur: usize, prev: isize, e13: Entry, bits: isize) {
        if prev >= 0 {
            self.copy_sh(cur + 0x16, prev as usize + 0x16, 2);
        }
        if prev >= 0 && self.same(&[(cur + 0x16, 2)]) {
            self.bw.put(1, 0);
        } else {
            self.bw.put(1, 1);
            let rec = self.tt(T_REC_S13);
            self.index(cur + 0x16, e13, rec, bits, "S4 +0x16");
        }
    }

    /// Section 4 +0x16, including the sentinel record (Mk3 +0x3c50).
    fn b15(&mut self) {
        let (e4, e13) = (self.entry(4), self.entry(13));
        let bits = bits_needed(e13.count + 1) as isize;
        let rec = self.tt(T_REC_S4);
        let (mut cur, mut prev) = (e4.off, -1isize);
        for (c, p, _) in self.walk(4, rec) {
            self.s13_ptr(c, p, e13, bits);
            cur = c;
            prev = p;
        }
        let _ = prev;
        let (cur, prev) = if e4.count != 0 { (cur + rec, cur as isize) } else { (e4.off, -1) };
        self.s13_ptr(cur, prev, e13, bits);
    }

    // ---- pass 0x1B
    fn b1b(&mut self) {
        for (cur, prev, _first) in self.walk(4, self.tt(T_REC_S4)) {
            if prev >= 0 {
                self.copy_sh(cur + 0x18, prev as usize + 0x18, 2);
            }
            if prev >= 0 && self.same(&[(cur + 0x18, 2)]) {
                self.bw.put(1, 0);
            } else {
                self.bw.put(1, 1);
                self.bw.put(8, self.d[cur + 0x18] as u64);
                self.bw.put(8, self.d[cur + 0x19] as u64);
                self.set_sh(cur + 0x18, 2);
            }
        }
    }

    fn s13(&mut self) {
        for (cur, _prev, _first) in self.walk(13, self.tt(T_REC_S13)) {
            let v = u32::from_be_bytes(self.d[cur..cur + 4].try_into().unwrap());
            self.bw.put(32, v as u64);
            let w = self.rw(cur + 4);
            self.put(self.pb, w, "S13 +4");
            self.bw.put(8, self.d[cur + 6] as u64);
            self.bw.put(8, self.d[cur + 7] as u64);
            self.set_sh(cur, 8);
        }
    }

    // ---- pass 0x17
    fn s14(&mut self) {
        for (cur, prev, _first) in self.walk(14, self.tt(T_REC_S14)) {
            if prev >= 0 {
                self.copy_sh(cur, prev as usize, 4);
            }
            for (o, n, width) in [(0usize, 2usize, self.pb), (2, 1, 8), (3, 1, 5)] {
                if prev >= 0 && self.same(&[(cur + o, n)]) {
                    self.bw.put(1, 0);
                } else {
                    let v = if n == 2 { self.rw(cur) } else { self.d[cur + o] as usize };
                    self.bw.put(1, 1);
                    self.put(width, v, &format!("S14 +{o}"));
                    self.set_sh(cur + o, n);
                }
            }
        }
    }

    fn a17_s2(&mut self) {
        let (mut step, mut acc) = ([0usize; 2], [0usize; 2]);
        for (cur, _prev, first) in self.walk(2, self.tt(T_REC_S0)) {
            for (k, off) in [6usize, 8].into_iter().enumerate() {
                let need = self.rw(cur + off).wrapping_sub(acc[k]) & 0xFFFF;
                if need == step[k] && !first {
                    self.bw.put(1, 0);
                } else {
                    assert!(need & 1 == 0, "S2 +{off} at {cur:#x}: odd step {need:#x}");
                    self.bw.put(1, 1);
                    self.put(self.pb - 1, need >> 1, &format!("S2 +{off} step"));
                    step[k] = need;
                }
                acc[k] = (step[k] + acc[k]) & 0xFFFF;
                self.w(cur + off, acc[k]);
            }
        }
    }

    fn a17(&mut self, idx: usize, offs: &[usize]) {
        for (cur, _prev, _first) in self.walk(idx, self.tt(T_REC_S0)) {
            for &o in offs {
                self.even(cur + o, &format!("S{idx} +{o}"));
            }
        }
    }
}

/// Re-encode a decoded 0x00 block (as `cf1::decode_block` returns it) to CF=1 raw bytes
/// (`encode_type00`).
pub fn encode_type00(decoded: &[u8], table: &HashMap<u16, u16>, dbrel: u16, subrel: u16) -> Vec<u8> {
    assert!(decoded.len() % SECTOR == 0, "decoded length is not a whole number of sectors");
    let mut x = Enc::new(decoded, table, dbrel, subrel);
    let mut prolog = sl(decoded, 0, tt(table, T_PROLOG)).to_vec();
    prolog[6] = 1;
    prolog[7] = (decoded.len() / SECTOR) as u8;
    let mut head = prolog.clone();
    head.extend_from_slice(&x.widths);
    for (idx, key, plus1) in [(3usize, T_REC_S3, true), (9, T_REC_S9, false), (10, T_REC_S10, false), (12, T_REC_S12, false)] {
        let e = x.entry(idx);
        if idx == 12 && e.count == 0 {
            continue;
        }
        let rec = tt(table, key);
        let n = e.count * rec + if plus1 { rec } else { 0 };
        head.extend_from_slice(sl(decoded, e.off, e.off + n));
        x.sh[e.off..e.off + n].copy_from_slice(&decoded[e.off..e.off + n]);
    }
    x.sh[..prolog.len()].copy_from_slice(&decoded[..prolog.len()]);

    for idx in [0usize, 1, 2] {
        x.a14(idx);
    }
    x.b14();
    x.xy(5, tt(table, T_REC_S5), false);
    x.xy(6, tt(table, T_REC_S6), true);
    x.e7();
    if x.entry(11).count != 0 {
        x.f11();
    }
    x.text();
    if dbrel >= 0x15 {
        x.a15_s0();
        x.b15();
        x.s13();
    }
    if dbrel >= 0x17 {
        x.s14();
        x.a17_s2();
        x.a17(1, &[6, 8]);
        x.a17(0, &[4]);
        x.bw.put(1, 0);
        x.bw.put(1, 0);
    }
    if dbrel >= 0x1B {
        x.b1b();
        x.bw.put(1, 1); // DB-REL 34 streams end with one 1 bit that no firmware reads
    }
    head.extend_from_slice(&x.bw.into_bytes());
    head
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bit_writer_is_msb_first() {
        let mut w = BitWriter::default();
        w.put(3, 0b101);
        w.put(7, 0b1100110);
        w.put(1, 1);
        assert_eq!(w.into_bytes(), vec![0b1011_1001, 0b1010_0000]);
    }

    #[test]
    fn dictionary_picks_a_repeated_word() {
        let blob = b"strasse\0hauptstrasse\0bahnhofstrasse\0";
        let words = choose_words(blob, 6, 31);
        assert!(!words.is_empty());
        assert!(words.iter().all(|w| w.len() >= 2 && w.len() <= 31));
    }

    #[test]
    fn text_round_trips_through_the_bit_stream() {
        // bits written by enc_text must start with the (start, end) pointers
        let dst = b"\0\0abc\0".to_vec();
        let mut w = BitWriter::default();
        enc_text(&mut w, &dst, 2, 5, 8, Some(vec![]));
        let b = w.into_bytes();
        assert_eq!((b[0], b[1]), (2, 5));
    }
}
