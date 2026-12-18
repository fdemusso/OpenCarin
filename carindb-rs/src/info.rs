//! `info` subcommand: ISO volume facts, root text files, superblock and build-info text of one disc,
//! optionally with the superblock offsets that differ from a second disc.

use std::io;

use crate::codec::{Decoded, decode_block};
use crate::iso::{CarinVolume, IsoImage, ISO_SECTOR};
use crate::tools::open;

/// Capacity of a single-layer DVD-R / DVD+R in bytes.
const DVD5_BYTES: u64 = 4_707_319_808;

fn field(pvd: &[u8], from: usize, to: usize) -> String {
    String::from_utf8_lossy(&pvd[from..to]).trim().to_string()
}

fn read_root_text(image: &IsoImage, name: &str) -> Option<String> {
    let f = image.files.get(name)?;
    Some(String::from_utf8_lossy(image.read_slice(f, 0, f.size as usize)).into_owned())
}

fn superblock(vol: &CarinVolume) -> io::Result<Vec<u8>> {
    let blk = vol.block(0).ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no block at sector 0"))?;
    match decode_block(&blk, vol) {
        Decoded::Data(d) => Ok(d.into_owned()),
        _ => Err(io::Error::other("superblock not decodable")),
    }
}

fn build_info(vol: &CarinVolume) -> Option<String> {
    let blk = vol.iter_blocks().find(|b| b.btype == 0x13)?;
    match decode_block(&blk, vol) {
        Decoded::Data(d) => Some(String::from_utf8_lossy(&d).replace('\0', " ")),
        _ => None,
    }
}

pub fn info(iso_path: &str, vs: Option<&str>) -> io::Result<()> {
    let vol = open(iso_path, false)?;
    let bytes = vol.image.bytes();
    let pvd = &bytes[16 * ISO_SECTOR..17 * ISO_SECTOR];
    let vol_sectors = u32::from_le_bytes(pvd[80..84].try_into().unwrap()) as u64;
    let size = bytes.len() as u64;
    println!("file size        {size} bytes ({} sectors of {ISO_SECTOR}), PVD volume size {vol_sectors} sectors", size / ISO_SECTOR as u64);
    let fits = vol_sectors * ISO_SECTOR as u64 <= DVD5_BYTES;
    println!("single layer     {} ({} bytes of volume, {} spare on {DVD5_BYTES})", if fits { "fits" } else { "does NOT fit" }, vol_sectors * ISO_SECTOR as u64, DVD5_BYTES as i64 - (vol_sectors * ISO_SECTOR as u64) as i64);
    println!("system id        {}", field(pvd, 8, 40));
    println!("volume id        {}", field(pvd, 40, 72));
    println!("volume set       {}", field(pvd, 190, 318));
    println!("publisher        {}", field(pvd, 318, 446));
    println!("preparer         {}", field(pvd, 446, 574));
    println!("created          {}", field(pvd, 813, 829));

    let mut names: Vec<_> = vol.image.files.values().collect();
    names.sort_by_key(|f| f.lba);
    println!("\nfiles (by LBA):");
    let tpd = names.iter().filter(|f| f.path.starts_with("/TPD/")).count();
    for f in names.into_iter().filter(|f| !f.path.starts_with("/TPD/")) {
        println!("  {:<14} lba {:>8}  {:>12} bytes", f.path, f.lba, f.size);
    }
    println!("  /TPD/*         {tpd} files (third-party data)");
    for n in ["/ABSTRACT", "/BIBLIOGR"] {
        if let Some(t) = read_root_text(&vol.image, n) {
            println!("\n{n}:\n{}", t.trim_end());
        }
    }

    let sb = superblock(&vol)?;
    let be16 = |b: &[u8], o: usize| u16::from_be_bytes([b[o], b[o + 1]]);
    println!("\nsuperblock 0x12  {} bytes, DB-REL (+0x1A) {}, +0x22 {:#06x}, CF=1 subrel {}", sb.len(), be16(&sb, 0x1a), be16(&sb, 0x22), vol.subrel);
    if let Some(t) = build_info(&vol) {
        println!("\nbuild info (0x13), conversion lines:");
        for l in t.lines().filter(|l| l.contains("conversion") || l.contains("release") || l.contains("access")) {
            println!("  {}", l.trim());
        }
    }

    if let Some(other) = vs {
        let vol2 = open(other, false)?;
        let sb2 = superblock(&vol2)?;
        let diff: Vec<String> = (0..sb.len().min(sb2.len())).filter(|&i| sb[i] != sb2[i]).map(|i| format!("{i:#x}")).collect();
        println!("\nsuperblock offsets differing from {other}: {}", if diff.is_empty() { "none".into() } else { diff.join(" ") });
    }
    Ok(())
}
