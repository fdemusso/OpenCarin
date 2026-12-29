//! `discverify system-blocks`: port of evidence/checks/arch_system_blocks.py
//! (system blocks 0x13, 0x07, 0x0B, 0x0A, the letter tries and the 0x0C city records).
use crate::disc::{be16, be32, bei32, cstr, inflate, Disc, Report};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Plain (CF 0) or zlib (CF 2) block named by `bid`: (type, cf, bytes including the 8-byte header).
fn block(disc: &Disc, bid: u32) -> (u16, u8, Vec<u8>) {
    let r = disc.raw((bid >> 8) as usize, (bid & 0xFF) as usize);
    let b = be32(r, 0);
    assert!(b == bid, "block id mismatch: found {b:#x}, wanted {bid:#x}");
    let (t, cf) = (be16(r, 4), r[6]);
    if cf == 2 {
        let mut body = Vec::new();
        assert!(inflate(r, &mut body), "zlib error in block {bid:#x}");
        let mut d = r[..8].to_vec();
        d.extend(body);
        (t, cf, d)
    } else {
        assert!(cf == 0, "block {bid:#x} has compression flag {cf}");
        (t, cf, r.to_vec())
    }
}

struct Country {
    unk26: u16,
    cb: u32,
    four: [u32; 4],
    sp: [u16; 4],
    lh: u16,
    cid: u16,
    iso: String,
    reg: String,
}

fn latin1(b: &[u8]) -> String {
    b.iter().map(|&c| c as char).collect()
}

pub fn run(path: &str) -> i32 {
    let disc = match Disc::open(path) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    let mut r = Report::default();
    let cd = crate::profile::cd_id(&disc);
    let px = cd.as_deref().and_then(crate::profile::poi_for);
    r.ok("P", px.is_some(), format!("an expected-value profile exists for CD-ID {}", cd.as_deref().unwrap_or("?")));
    let px = px.unwrap_or(&crate::profile::POI_21708);
    let sx = crate::profile::system_for(cd.as_deref());

    let mut tmap: HashMap<u32, u16> = HashMap::new();
    disc.walk_loose(|v, h| {
        tmap.insert(v as u32, h.btype);
    });
    let btype = |bid: u32| tmap.get(&(bid >> 8)).copied();
    let blocks_of = |t: u16, limit: usize| -> Vec<u32> {
        let mut out: Vec<u32> = tmap.iter().filter(|(_, ty)| **ty == t).map(|(s, _)| *s).collect();
        out.sort_unstable();
        if limit > 0 {
            out.truncate(limit);
        }
        out
    };

    // ---- 0x13
    let (t, cf, d) = block(&disc, 0x201);
    r.ok("", t == 0x13 && cf == 2 && d.len() == 1024, format!("0x13 at sector 2: zlib, {} bytes decompressed", d.len()));
    let h4 = [be16(&d, 8), be16(&d, 10), be16(&d, 12), be16(&d, 14)];
    r.ok("", h4 == [0x10, 1, 0x1C, 1], "0x13 descriptors {0x10,1} {0x1C,1}");
    let s0: Vec<u16> = (0..6).map(|i| be16(&d, 0x10 + 2 * i)).collect();
    r.ok("", s0 == [1, 34, 0x38, 9, 0x41, 15], format!("0x13 section 0 = {s0:?}"));
    r.ok("", cstr(&d, 0x38) == "no label" && cstr(&d, 0x41) == "no description", "0x13 strings at 0x38 / 0x41");
    let cst: Vec<u32> = (0..4).map(|i| be32(&d, 0x1C + 4 * i)).collect();
    r.ok("", cst == [111111111, 222222222, 333333333, 444444444], format!("0x13 section 1 starts with 111,111,111 x 1..4 {cst:?}"));
    let s1: Vec<u16> = (0..6).map(|i| be16(&d, 0x2C + 2 * i)).collect();
    r.ok("", s1[..3] == [1, 1, 34] && s1[3] == 0x50 && s1[5] == 0, format!("0x13 section 1 tail (1, 1, DB-REL, 0x50, len, 0) = {s1:?}"));
    let txt = cstr(&d, 0x50);
    r.ok(
        "",
        s1[4] as usize == txt.len() + 1 && txt.starts_with("\n1.  name:"),
        format!("0x13 build text length {} matches section 1 and starts with name line", txt.len() + 1),
    );
    println!("INFO {}", txt.split('\n').nth(1).unwrap_or("").trim());

    // ---- 0x07
    let (t, cf, d) = block(&disc, 0x304);
    r.ok("", t == 7 && cf == 0, "0x07 at sector 3 (plain, 4 sectors)");
    let d6: Vec<u16> = (0..6).map(|i| be16(&d, 8 + 2 * i)).collect();
    r.ok("", d6 == [0x174, 40, 0x264, 13, 0x382, sx.s2_records], format!("0x07 descriptors {{0x174,40}} {{0x264,13}} {{0x382,{}}}", sx.s2_records));
    let mut sq: BTreeSet<[i32; 4]> = BTreeSet::new();
    let mut nz = 0;
    for i in 0..12 {
        let o = 0x14 + 28 * i;
        let square = [bei32(&d, o + 4), bei32(&d, o + 8), bei32(&d, o + 12), bei32(&d, o + 16)];
        if square.iter().any(|&v| v != 0) {
            sq.insert(square);
            nz += 1;
        }
    }
    r.ok("", sq.len() == 1 && nz == 11, format!("0x07: 11 layer records share one root square {sq:?}; one record has an all-zero square"));
    let cats: Vec<(u16, u16, u16)> = (0..40).map(|i| (be16(&d, 0x174 + 6 * i), be16(&d, 0x176 + 6 * i), be16(&d, 0x178 + 6 * i))).collect();
    r.ok("", cats.iter().all(|c| c.2 == 0), "0x07 SECTION_0: 40 records (category, name offset, 0)");
    match px.categories_exact {
        None => {
            r.ok("", cats.windows(2).all(|w| w[0].0 <= w[1].0), "0x07 SECTION_0 category codes ascending");
        }
        Some(want) => {
            let got: Vec<u16> = cats.iter().map(|c| c.0).collect();
            r.ok("", got == want, "0x07 SECTION_0 category codes are not ascending: the list of this disc, in order, is the profile's");
        }
    }
    r.ok("", cats.iter().all(|c| d[c.1 as usize] == 0), "0x07 SECTION_0: every category name is empty (offset points at a NUL)");
    println!("INFO categories {:?}", cats.iter().map(|c| c.0).collect::<Vec<_>>());
    let kd = 2e9 / 360.0;
    let sq0 = sq.iter().next().copied().unwrap_or([0; 4]);
    let [x0, y0, x1, y1] = sq0.map(|v| v as i64);
    r.ok(
        "",
        x1 - x0 == 3 << 29 && y1 - y0 == 3 << 29,
        format!(
            "0x07 root square is 3 * 2^29 = {} units wide: lon {:.2}..{:.2}, lat {:.2}..{:.2}",
            3i64 << 29,
            x0 as f64 / kd - 30.0,
            x1 as f64 / kd - 30.0,
            y0 as f64 / kd,
            y1 as f64 / kd
        ),
    );
    let params: Vec<[u16; 4]> = (0..12)
        .map(|i| {
            let o = 0x14 + 28 * i + 0x14;
            [be16(&d, o), be16(&d, o + 2), be16(&d, o + 4), be16(&d, o + 6)]
        })
        .collect();
    let exp: [[u16; 4]; 12] = [
        [6, 0, 1, 0], [0, 0, 0, 0], [0, 1200, 3000, 0], [1, 120, 1200, 0], [2, 1, 120, 0], [0, 320, 1200, 0],
        [2, 40, 120, 0], [2, 1, 40, 0], [0, 0, 0, 0], [1, 120, 320, 0], [0, 1200, 3000, 0], [65535, 3000, 65535, 0],
    ];
    r.ok("", params == exp, "0x07 layer parameters (4 x u16 at record +0x14) equal the table of 02-geo section 7.3 for the 12 records");
    r.ok("", params.iter().all(|p| p[3] == 0), "0x07 layer param 3 is 0 on every record");
    r.ok(
        "",
        params[4][2] == params[3][1] && params[3][2] == params[2][1] && params[2][2] == 3000,
        "road layers 0x03 -> 0x02 -> 0x01: param 2 equals param 1 of the next coarser layer (120, 1200, 3000)",
    );
    let hex: String = d[0x164..0x174].iter().map(|b| format!("{b:02x}")).collect();
    println!("INFO 0x07 +0x164 trailer {hex}");

    // ---- 0x0B
    let mut letters: Vec<(u8, u8, u16, Option<u16>)> = Vec::new();
    for bid in [0x701u32, 0x801] {
        let (t, _, d) = block(&disc, bid);
        r.ok("", t == 0x0B, format!("0x0B at {}", bid >> 8));
        r.ok("", (be16(&d, 8), be16(&d, 10)) == (0x0C, sx.letters), format!("0x0B descriptor {{0x0C, {}}}", sx.letters));
        for i in 0..sx.letters as usize {
            let o = 0x0C + 12 * i;
            letters.push((d[o + 4], d[o + 5], be16(&d, o + 10), btype(be32(&d, o))));
        }
    }
    r.ok(
        "",
        letters.iter().all(|x| x.1 == 1 && x.2 == 0 && x.3 == Some(0x0A)) && letters.len() == 2 * sx.letters as usize,
        format!("0x0B: all {} records are leaf = 1, align = 0 and name a 0x0A block", 2 * sx.letters),
    );

    // ---- 0x0A
    let mut countries: BTreeMap<(u32, String), Country> = BTreeMap::new();
    for bid in sx.country_blocks {
        let (t, _, d) = block(&disc, bid);
        r.ok("", t == 0x0A, format!("0x0A block {bid:#x}"));
        let (o0, n0) = (be16(&d, 8) as usize, be16(&d, 10) as usize);
        let (o1, n1) = (be16(&d, 12), be16(&d, 14) as usize);
        let z = (be16(&d, 16), be16(&d, 18));
        let (o3, n3) = (be16(&d, 20) as usize, be16(&d, 22) as usize);
        println!("INFO 0x0A descriptors {:#x} {} {:#x} {} {:?} {:#x} {}", o0, n0, o1, n1, z, o3, n3);
        let mut recs: Vec<(String, u16, u32)> = Vec::new();
        for i in 0..n0 {
            let o = o0 + 8 * i;
            recs.push((cstr(&d, be16(&d, o) as usize), be16(&d, o + 2), be32(&d, o + 4)));
        }
        r.ok("", recs.len() == n0 && recs.iter().all(|x| !x.0.is_empty()), format!("0x0A S0: {n0} entries (NAME_OFF, LANGUAGE, REC_OFF) with non-empty names"));
        let strides: BTreeSet<u32> = recs.windows(2).filter(|w| w[1].2 > w[0].2).map(|w| w[1].2 - w[0].2).collect();
        for (nm, _lang, ro) in &recs {
            let rr = &d[*ro as usize..*ro as usize + 56];
            countries.insert(
                (bid, nm.clone()),
                Country {
                    cb: be32(rr, 0),
                    four: [be32(rr, 8), be32(rr, 12), be32(rr, 16), be32(rr, 20)],
                    sp: [be16(rr, 0x1C), be16(rr, 0x1E), be16(rr, 0x20), be16(rr, 0x22)],
                    lh: be16(rr, 0x24),
                    unk26: be16(rr, 0x26),
                    cid: be16(rr, 0x28),
                    iso: latin1(&rr[0x2E..0x30]),
                    reg: latin1(&rr[0x32..0x34]),
                },
            );
        }
        r.ok(
            "",
            strides.iter().copied().collect::<Vec<_>>() == [56] || n1 == n0,
            format!("0x0A S1 record stride {:?} (56 expected)", strides.iter().collect::<Vec<_>>()),
        );
        r.ok(
            "",
            n3 > 0 && (0..n3).all(|i| btype(be32(&d, o3 + 12 * i)) == Some(0x11)),
            format!("0x0A S3: {n3} records of 12 B all point at 0x11 blocks"),
        );
        r.ok(
            "",
            countries.iter().all(|((b, k), v)| *b != bid || k == "europe" || v.cb == 0 || btype(v.cb) == Some(0x0D)),
            "0x0A CITY_TRIE BLOCK_ID is a 0x0D block for every country",
        );
    }
    let mut real: BTreeMap<String, &Country> = BTreeMap::new();
    for ((_, k), v) in &countries {
        if k != "europe" {
            real.insert(k.clone(), v); // later block wins, as in the Python dict
        }
    }
    let names: BTreeSet<&str> = real.keys().map(|s| s.as_str()).collect();
    r.ok(
        "",
        real.keys().all(|n| *n == n.to_lowercase()) && ["\u{f6}sterreich", "belgi\u{eb}", "espa\u{f1}a"].iter().all(|n| names.contains(n)),
        "country names are lowercase Latin-1 NUL-terminated strings (osterreich, belgie, espana with their accents)",
    );
    let mut flag26: Vec<&str> = real.values().filter(|v| v.unk26 != 0).map(|v| v.iso.as_str()).collect();
    flag26.sort_unstable();
    let mut want26: Vec<&str> = sx.flag26.split(' ').collect();
    want26.sort_unstable();
    r.ok("", flag26 == want26, format!("0x0A +0x26 is non-zero exactly for {flag26:?}"));
    let cid: HashMap<&str, u16> = real.values().map(|v| (v.iso.as_str(), v.cid)).collect();
    let c = |k: &str| cid.get(k).copied();
    r.ok(
        "",
        c("al") == Some(0x02) && c("ad") == Some(0x05) && c("at") == Some(0x0E) && c("gb") == Some(0xDF) && c("rs") == Some(0xF5) && c("me") == Some(0xF6),
        "COUNTRY_ID al 0x02, ad 0x05, at 0x0E, gb 0xDF, rs 0xF5, me 0xF6",
    );
    let cid_set: BTreeSet<u16> = cid.values().copied().collect();
    r.ok("", cid_set.len() == cid.len(), "COUNTRY_IDs are unique");
    r.ok("", real.values().all(|v| v.four == [11, 22, 33, 44]), "0x0A +0x08 four u32 = 11, 22, 33, 44 for every country");
    r.ok("", real.values().all(|v| v.sp == [500, 300, 1000, 500]), "0x0A +0x1C = 500, 300, 1000, 500 for every country");
    let left: Vec<&str> = real.iter().filter(|(_, v)| v.lh == 1).map(|(k, _)| k.as_str()).collect();
    r.ok("", left == ["ireland", "united kingdom"], format!("0x0A LEFT_HAND = 1 only for {left:?}"));
    r.ok(
        "",
        real.get("united kingdom").map(|v| v.cid == 0xDF && v.iso == "gb").unwrap_or(false),
        "0x0A COUNTRY_ID of the United Kingdom is 0xDF, ISO_CC 'gb'",
    );
    r.ok("", real.values().all(|v| v.reg == "eu"), "0x0A REGION = 'eu' for every country");
    println!("INFO countries {} + pseudo-country europe: {}", real.len(), countries.keys().filter(|k| k.1 == "europe").count());

    // ---- letter tries 0x0D / 0x0F / 0x11: leaf = 1 -> block of type - 1, leaf = 0 -> same type, align = 0
    for (t, limit) in [(0x0Du16, 0usize), (0x0F, 400), (0x11, 400)] {
        let (mut nrec, mut leaf1, mut leaf0, mut bad) = (0, 0, 0, 0);
        for sec in blocks_of(t, limit) {
            let ln = be32(disc.raw(sec as usize, 1), 0) & 0xFF;
            let (_, _, d) = block(&disc, (sec << 8) | ln);
            let (off, cnt) = (be16(&d, 8) as usize, be16(&d, 10) as usize);
            for i in 0..cnt {
                let o = off + 12 * i;
                let (b, lf, al) = (be32(&d, o), d[o + 5], be16(&d, o + 10));
                nrec += 1;
                let want = if lf == 1 { t - 1 } else { t };
                leaf1 += (lf == 1) as u32;
                leaf0 += (lf == 0) as u32;
                if al != 0 || (lf != 0 && lf != 1) || btype(b) != Some(want) {
                    bad += 1;
                }
            }
        }
        let which = if limit == 0 { "all".to_string() } else { format!("the first {limit}") };
        r.ok(
            "",
            nrec > 0 && bad == 0,
            format!("{t:#04x} trie: {nrec} records ({leaf1} leaf, {leaf0} inner) in {which} blocks follow the leaf rule, align = 0; {bad} exceptions"),
        );
    }

    // ---- 0x0C city records
    let (mut nrec, mut bad) = (0, 0);
    for sec in blocks_of(0x0C, 200) {
        let ln = be32(disc.raw(sec as usize, 1), 0) & 0xFF;
        let (_, _, d) = block(&disc, (sec << 8) | ln);
        let (o0, n0) = (be16(&d, 8) as usize, be16(&d, 10) as usize);
        let (o1, n1) = (be16(&d, 12) as usize, be16(&d, 14) as usize);
        if o0 + 8 * n0 != o1 {
            bad += 1;
        }
        for i in 0..n1 {
            let o = o1 + 24 * i;
            let (rb, tile) = (be32(&d, o), be32(&d, o + 0x0C));
            nrec += 1;
            if rb != 0 && btype(rb) != Some(0x0F) {
                bad += 1;
            }
            if tile != 0 && btype(tile) != Some(0x00) {
                bad += 1;
            }
        }
    }
    r.ok(
        "",
        nrec > 0 && bad == 0,
        format!("0x0C: {nrec} city records (S1, 24 B) in the first 200 blocks: +0x00 BLOCK_ID is a 0x0F block (road-trie root), +0x0C a 0x00 tile; S0 (8 B) is followed directly by S1; {bad} exceptions"),
    );
    r.summary()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latin1_maps_bytes_to_chars() {
        assert_eq!(latin1(&[0x65, 0xF6]), "e\u{f6}");
    }

    #[test]
    fn cstr_reads_until_nul() {
        let d = b"xxno label\0yy";
        assert_eq!(cstr(d, 2), "no label");
    }

    #[test]
    #[should_panic]
    fn cstr_without_nul_panics() {
        cstr(b"abc", 0);
    }
}
