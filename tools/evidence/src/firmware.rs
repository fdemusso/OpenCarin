//! `evidence firmware-verify`: recompute sha256 of firmware evidence binaries.

use crate::model;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

#[derive(Debug, PartialEq)]
pub enum Outcome {
    Ok,
    Mismatch(String),
    Missing,
}

pub fn sha256_file(p: &Path) -> std::io::Result<String> {
    let mut f = std::fs::File::open(p)?;
    let mut h = Sha256::new();
    std::io::copy(&mut f, &mut h)?;
    Ok(hex::encode(h.finalize()))
}

pub fn verify_one(dir: &Path, binary: &str, expected: &str) -> Outcome {
    match sha256_file(&dir.join(binary)) {
        Ok(got) if got.eq_ignore_ascii_case(expected) => Outcome::Ok,
        Ok(got) => Outcome::Mismatch(got),
        Err(_) => Outcome::Missing,
    }
}

pub fn cmd_firmware(root: &Path, fw_dir: Option<PathBuf>, strict: bool) -> u8 {
    let (claims, errors) = model::load_all(&root.join("evidence").join("claims"));
    if !errors.is_empty() {
        for e in &errors {
            eprintln!("{e}");
        }
        return 1;
    }
    let dir = fw_dir.unwrap_or_else(|| root.join("firmware_extracted"));
    let (mut ok, mut bad, mut missing) = (0, 0, 0);
    for c in &claims {
        for ev in c.claim.evidence.iter().filter(|e| e.kind == "firmware") {
            let bin = ev.binary.as_deref().unwrap_or("");
            match verify_one(&dir, bin, ev.sha256.as_deref().unwrap_or("")) {
                Outcome::Ok => ok += 1,
                Outcome::Mismatch(got) => {
                    bad += 1;
                    println!("MISMATCH {} {bin}: expected {}, got {got}", c.claim.id, ev.sha256.as_deref().unwrap_or(""));
                }
                Outcome::Missing => {
                    missing += 1;
                    println!("MISSING  {} {bin} (not in {})", c.claim.id, dir.display());
                }
            }
        }
    }
    println!("firmware evidence: {ok} ok, {bad} mismatch, {missing} missing");
    if bad > 0 || (strict && missing > 0) {
        1
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("b.bin"), b"abc").unwrap();
        let h = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(verify_one(d.path(), "b.bin", h), Outcome::Ok);
        assert!(matches!(verify_one(d.path(), "b.bin", &"0".repeat(64)), Outcome::Mismatch(_)));
        assert_eq!(verify_one(d.path(), "nope", h), Outcome::Missing);
    }
}
