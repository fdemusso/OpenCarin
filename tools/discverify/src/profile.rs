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
};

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

pub fn poi_for(id: &str) -> Option<&'static PoiExpect> {
    [&POI_21708, &POI_21734].into_iter().find(|p| p.cd_id == id)
}

pub fn layout_for(id: &str) -> Option<&'static LayoutExpect> {
    [&LAYOUT_21708, &LAYOUT_21734].into_iter().find(|p| p.cd_id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profiles_are_internally_consistent() {
        for p in [&LAYOUT_21708, &LAYOUT_21734] {
            assert_eq!(p.types.iter().map(|t| t.1 as usize).sum::<usize>(), p.blocks, "{}", p.cd_id);
            assert_eq!(p.cf.iter().sum::<u32>() as usize, p.blocks, "{}", p.cd_id);
            assert_eq!(layout_for(p.cd_id).unwrap().cd_id, p.cd_id);
        }
        assert!(layout_for("00000").is_none());
    }
}
