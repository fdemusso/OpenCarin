//! Per-disc expected values. The structural assertions of the checks hold on every DVD of the
//! DB-REL 34 family; the absolute numbers (sector counts, block counts, ranges) are specific to one
//! disc and live here, keyed by the CD-ID printed in the image's `/ABSTRACT`.
use crate::disc::Disc;

/// CD-ID from `/ABSTRACT` ("CD number :21734"), if the file exists and says so.
pub fn cd_id(disc: &Disc) -> Option<String> {
    let f = disc.img.files.get("/ABSTRACT")?;
    let text = String::from_utf8_lossy(disc.img.read(f, 0, f.size as usize)).to_string();
    let i = text.find("CD number")?;
    let digits: String = text[i + 9..].chars().skip_while(|c| !c.is_ascii_digit()).take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        None
    } else {
        Some(digits)
    }
}

pub struct LayoutExpect {
    pub cd_id: &'static str,
    /// sectors in DB_0
    pub db0_sectors: usize,
    /// BLOCK_ID of the first block of DB_1
    pub db1_first: u32,
    /// last virtual sector of DB_1
    pub db1_last: usize,
    /// CF=1 block counts for types 0x00, 0x14, 0x15, 0x16, 0x1C, 0x1D, 0x1E
    pub cf1: [u32; 7],
    pub blocks: usize,
    /// COMPRESSION_FLAG counts for CF = 0, 1, 2
    pub cf: [u32; 3],
    /// (type, count) for every type present
    pub types: &'static [(u16, u32)],
    /// coverage box A at superblock +0x34 in degrees: SW lon, SW lat, NE lon, NE lat
    pub cov_a: [f64; 4],
    /// coverage box B at superblock +0x50, same order
    pub cov_b: [f64; 4],
}

pub const LAYOUT_21708: LayoutExpect = LayoutExpect {
    cd_id: "21708",
    db0_sectors: 4194199,
    db1_first: 0x4000002B,
    db1_last: 6489786,
    cf1: [86107, 186, 1446, 7719, 318, 80, 14],
    blocks: 315095,
    cf: [24806, 96433, 193856],
    types: &[
        (0x12, 1), (0x13, 1), (0x07, 1), (0x0B, 2), (0x0A, 2), (0x0D, 10), (0x0C, 4537), (0x0F, 1661), (0x0E, 74247),
        (0x11, 921), (0x10, 9518), (0x08, 117), (0x09, 13348), (0x06, 2688), (0x00, 91756), (0x04, 80825),
        (0x03, 6740), (0x02, 3580), (0x01, 2710), (0x16, 14661), (0x15, 4511), (0x1C, 1461), (0x14, 358),
        (0x1D, 172), (0x1E, 53), (0x18, 13), (0x17, 920), (0x1B, 1), (0x1A, 1), (0x19, 279),
    ],
    cov_a: [-28.83, 27.64, 135.14, 70.48],
    cov_b: [-28.83, 27.64, 18.86, 60.83],
};

pub const LAYOUT_21734: LayoutExpect = LayoutExpect {
    cd_id: "21734",
    db0_sectors: 4194226,
    db1_first: 0x40000022,
    db1_last: 7219478,
    cf1: [91651, 250, 2265, 11049, 544, 103, 14],
    blocks: 365339,
    cf: [46710, 106518, 212111],
    types: &[
        (0x00, 99355), (0x01, 2830), (0x02, 3709), (0x03, 7137), (0x04, 88325), (0x06, 11242), (0x07, 1), (0x08, 289),
        (0x09, 29909), (0x0A, 2), (0x0B, 2), (0x0C, 4859), (0x0D, 10), (0x0E, 78804), (0x0F, 1722), (0x10, 11699),
        (0x11, 1070), (0x12, 1), (0x13, 1), (0x14, 397), (0x15, 4885), (0x16, 15872), (0x17, 1076), (0x18, 13),
        (0x19, 282), (0x1A, 1), (0x1B, 1), (0x1C, 1605), (0x1D, 187), (0x1E, 53),
    ],
    cov_a: [-28.83, 27.64, 149.99, 70.48],
    cov_b: [-28.83, 27.64, 18.86, 60.83],
};

/// DVD 21729, Western Europe, build weu_hw_her_bmw_2016_q4_20170125b.
pub const LAYOUT_21729: LayoutExpect = LayoutExpect {
    cd_id: "21729",
    db0_sectors: 4194231,
    db1_first: 0x40000023,
    db1_last: 6846283,
    cf1: [90331, 244, 2268, 11046, 546, 104, 14],
    blocks: 333513,
    cf: [23069, 105181, 205263],
    types: &[
        (0x00, 96782), (0x01, 2812), (0x02, 3697), (0x03, 7060), (0x04, 86139), (0x06, 2858), (0x07, 1), (0x08, 118),
        (0x09, 14409), (0x0A, 2), (0x0B, 2), (0x0C, 4731), (0x0D, 10), (0x0E, 77548), (0x0F, 1706), (0x10, 10521),
        (0x11, 1003), (0x12, 1), (0x13, 1), (0x14, 397), (0x15, 4826), (0x16, 15810), (0x17, 958), (0x18, 13),
        (0x19, 279), (0x1A, 1), (0x1B, 1), (0x1C, 1588), (0x1D, 186), (0x1E, 53),
    ],
    cov_a: [-28.83, 27.64, 149.99, 70.48],
    cov_b: [-28.83, 27.64, 18.86, 60.83],
};

/// DVD 21730, Eastern Europe, build eeu_hw_her_bmw_2016_q4_20170120b.
pub const LAYOUT_21730: LayoutExpect = LayoutExpect {
    cd_id: "21730",
    db0_sectors: 4194211,
    db1_first: 0x40000032,
    db1_last: 6417914,
    cf1: [106800, 263, 2830, 13827, 660, 113, 14],
    blocks: 354851,
    cf: [47602, 124768, 182481],
    types: &[
        (0x00, 115599), (0x01, 2801), (0x02, 3808), (0x03, 7633), (0x04, 85147), (0x06, 7511), (0x07, 1), (0x08, 101),
        (0x09, 30708), (0x0A, 2), (0x0B, 2), (0x0C, 5394), (0x0D, 10), (0x0E, 51256), (0x0F, 1261), (0x10, 11456),
        (0x11, 1063), (0x12, 1), (0x13, 1), (0x14, 417), (0x15, 5665), (0x16, 21948), (0x17, 958), (0x18, 13),
        (0x19, 279), (0x1A, 1), (0x1B, 1), (0x1C, 1587), (0x1D, 174), (0x1E, 53),
    ],
    cov_a: [-9.16, 34.81, 150.00, 80.62],
    cov_b: [4.59, 34.81, 150.00, 80.62],
};

/// DVD 21735, Eastern Europe, build eeu_hw_her_bmw_2017_q4_20180430b. The values are those of the image
/// `HIGH_2019_13092018_POI_20210715.iso`, which was changed after mastering (see `PATCH_21735`): an unmodified
/// 21735 would have fewer 0x06, 0x08 and 0x09 blocks and a shorter DB_1, and would fail here.
pub const LAYOUT_21735: LayoutExpect = LayoutExpect {
    cd_id: "21735",
    db0_sectors: 4194212,
    db1_first: 0x4000001D,
    db1_last: 6991285,
    cf1: [113125, 263, 2847, 13958, 660, 115, 14],
    blocks: 388659,
    cf: [65113, 131249, 192297],
    types: &[
        (0x00, 122631), (0x01, 2819), (0x02, 3822), (0x03, 7863), (0x04, 89383), (0x06, 18278), (0x07, 1), (0x08, 144),
        (0x09, 38174), (0x0A, 2), (0x0B, 2), (0x0C, 5926), (0x0D, 11), (0x0E, 52695), (0x0F, 1295), (0x10, 13095),
        (0x11, 1176), (0x12, 1), (0x13, 1), (0x14, 417), (0x15, 5688), (0x16, 22036), (0x17, 1076), (0x18, 13),
        (0x19, 282), (0x1A, 1), (0x1B, 1), (0x1C, 1599), (0x1D, 174), (0x1E, 53),
    ],
    cov_a: [-9.16, 34.81, 150.00, 80.62],
    cov_b: [4.59, 34.81, 150.00, 80.62],
};

/// Expected values of the system blocks 0x07, 0x0B and 0x0A that depend on the country list of the disc.
pub struct SystemExpect {
    pub cd_id: &'static str,
    /// records of 0x07 SECTION_2 (one per country, without the pseudo-country europe)
    pub s2_records: u16,
    /// records in each of the two 0x0B blocks
    pub letters: u16,
    /// BLOCK_IDs of the two 0x0A blocks
    pub country_blocks: [u32; 2],
    /// ISO codes of the countries whose 0x0A record has a non-zero u16 at +0x26
    pub flag26: &'static str,
}

pub const SYSTEM_21708: SystemExpect =
    SystemExpect { cd_id: "21708", s2_records: 43, letters: 18, country_blocks: [0x904, 0xd04], flag26: "be cz de gi li lu me nl at ch sk rs" };
pub const SYSTEM_21734: SystemExpect = SystemExpect { cd_id: "21734", ..SYSTEM_21708 };
pub const SYSTEM_21729: SystemExpect = SystemExpect { cd_id: "21729", ..SYSTEM_21708 };
/// The Eastern Europe discs list 42 countries (no Gibraltar); the first 0x0A block is one sector longer, so the second one
/// starts at sector 14.
pub const SYSTEM_21730: SystemExpect =
    SystemExpect { cd_id: "21730", s2_records: 42, letters: 17, country_blocks: [0x905, 0xe05], flag26: "be cz de li lu me nl at ch sk rs" };
pub const SYSTEM_21735: SystemExpect = SystemExpect { cd_id: "21735", ..SYSTEM_21730 };

/// Expected values of the 0x07 category table and the 0x06 POI blocks.
pub struct PoiExpect {
    pub cd_id: &'static str,
    /// exact order of the 40 category codes in 0x07 SECTION_0 when it is not ascending
    pub categories_exact: Option<&'static [u16]>,
    /// 0x06 records and blocks
    pub records: u64,
    pub blocks: usize,
    /// category codes used by 0x06 records but missing from the 0x07 list
    pub unlisted_used: &'static [u16],
    /// 0x06 records whose link to the 0x10 detail block is 0
    pub null_links: u64,
}

pub const POI_21708: PoiExpect =
    PoiExpect { cd_id: "21708", categories_exact: None, records: 2048403, blocks: 2688, unlisted_used: &[], null_links: 0 };

pub const POI_21734: PoiExpect = PoiExpect {
    cd_id: "21734",
    categories_exact: Some(&[
        12, 13, 14, 15, 16, 20, 21, 22, 24, 25, 26, 29, 30, 31, 32, 35, 37, 38, 39, 40, 41, 42, 43, 44, 45, 47, 28, 49, 50, 51,
        52, 53, 54, 55, 56, 57, 58, 59, 60, 61,
    ]),
    records: 5118481,
    blocks: 11242,
    unlisted_used: &[48],
    null_links: 68353,
};

pub const POI_21729: PoiExpect =
    PoiExpect { cd_id: "21729", categories_exact: None, records: 2274231, blocks: 2858, unlisted_used: &[], null_links: 0 };

pub const POI_21730: PoiExpect =
    PoiExpect { cd_id: "21730", categories_exact: None, records: 2486980, blocks: 7511, unlisted_used: &[], null_links: 0 };

/// Every 0x06 block of the changed image is counted: the original layer, now unreferenced, and the added one that repeats it.
pub const POI_21735: PoiExpect = PoiExpect {
    cd_id: "21735",
    categories_exact: POI_21734.categories_exact,
    records: 5645790,
    blocks: 18278,
    unlisted_used: &[48],
    null_links: 33456,
};

/// What `poi-patch` must find: is the 0x06 layer the 0x07 directory names the one the disc was mastered with?
pub struct PatchExpect {
    pub cd_id: &'static str,
    /// the primary volume descriptor holds the signature of UltraISO
    pub ultraiso: bool,
    /// (type, count) of the blocks after the last 0x19 block, and their sectors
    pub tail: &'static [(u16, u32)],
    pub tail_sectors: u32,
    /// 0x06 records of the layer BLOCK_MAP names; all of them are in the layer the 0x07 directory names
    pub mapped_records: usize,
    /// records only the layer of the 0x07 directory has
    pub added_records: usize,
}

pub const PATCH_21729: PatchExpect =
    PatchExpect { cd_id: "21729", ultraiso: false, tail: &[], tail_sectors: 0, mapped_records: 2274231, added_records: 0 };
pub const PATCH_21730: PatchExpect =
    PatchExpect { cd_id: "21730", ultraiso: false, tail: &[], tail_sectors: 0, mapped_records: 2486980, added_records: 0 };
pub const PATCH_21735: PatchExpect = PatchExpect {
    cd_id: "21735",
    ultraiso: true,
    tail: &[(0x06, 10371), (0x08, 43), (0x09, 6427)],
    tail_sectors: 173359,
    mapped_records: 2806167,
    added_records: 33456,
};

const LAYOUTS: [&LayoutExpect; 5] = [&LAYOUT_21708, &LAYOUT_21734, &LAYOUT_21729, &LAYOUT_21730, &LAYOUT_21735];
const POIS: [&PoiExpect; 5] = [&POI_21708, &POI_21734, &POI_21729, &POI_21730, &POI_21735];
const SYSTEMS: [&SystemExpect; 5] = [&SYSTEM_21708, &SYSTEM_21734, &SYSTEM_21729, &SYSTEM_21730, &SYSTEM_21735];
const PATCHES: [&PatchExpect; 3] = [&PATCH_21729, &PATCH_21730, &PATCH_21735];

pub fn poi_for(id: &str) -> Option<&'static PoiExpect> {
    POIS.into_iter().find(|p| p.cd_id == id)
}

pub fn layout_for(id: &str) -> Option<&'static LayoutExpect> {
    LAYOUTS.into_iter().find(|p| p.cd_id == id)
}

/// Falls back to the values of 21708 for a disc without a profile, as the checks did before the profiles existed.
pub fn system_for(id: Option<&str>) -> &'static SystemExpect {
    SYSTEMS.into_iter().find(|p| Some(p.cd_id) == id).unwrap_or(&SYSTEM_21708)
}

/// None for the two reference discs: `poi-patch` was not run on them.
pub fn patch_for(id: &str) -> Option<&'static PatchExpect> {
    PATCHES.into_iter().find(|p| p.cd_id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profiles_are_internally_consistent() {
        for p in LAYOUTS {
            assert_eq!(p.types.iter().map(|t| t.1 as usize).sum::<usize>(), p.blocks, "{}", p.cd_id);
            assert_eq!(p.cf.iter().sum::<u32>() as usize, p.blocks, "{}", p.cd_id);
            assert_eq!(layout_for(p.cd_id).unwrap().cd_id, p.cd_id);
        }
        assert!(layout_for("00000").is_none());
    }

    /// The 0x06 and 0x0A figures of the profiles of one disc have to agree with each other.
    #[test]
    fn profiles_of_one_disc_agree() {
        for l in LAYOUTS {
            let n = |t: u16| l.types.iter().find(|x| x.0 == t).unwrap().1;
            let p = poi_for(l.cd_id).unwrap();
            assert_eq!(n(0x06) as usize, p.blocks, "{}", l.cd_id);
            assert_eq!(system_for(Some(l.cd_id)).cd_id, l.cd_id);
            if let Some(x) = patch_for(l.cd_id) {
                let copies = if x.added_records > 0 { 2 } else { 1 };
                assert_eq!(p.records as usize, copies * x.mapped_records + x.added_records, "{}", l.cd_id);
                assert_eq!(p.null_links as usize, x.added_records, "{}", l.cd_id);
            }
        }
    }

    /// The numbers that were literals in the checks before they moved here. The two reference discs must keep them.
    #[test]
    fn reference_discs_keep_the_former_literals() {
        for id in [Some("21708"), Some("21734"), Some("00000"), None] {
            let s = system_for(id);
            assert_eq!((s.s2_records, s.letters, s.country_blocks), (43, 18, [0x904, 0xd04]));
            assert_eq!(s.flag26, "be cz de gi li lu me nl at ch sk rs");
        }
        for l in [&LAYOUT_21708, &LAYOUT_21734] {
            assert_eq!(l.cov_b, [-28.83, 27.64, 18.86, 60.83]);
        }
        assert!(patch_for("21708").is_none() && patch_for("21734").is_none());
    }
}
