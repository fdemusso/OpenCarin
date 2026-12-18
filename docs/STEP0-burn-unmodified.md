# Step 0: burn an unmodified disc and see whether the unit takes it

Purpose: separate "the medium and the burn work" from "my edited data works". Nothing is changed in the
image. If this step fails, no later step (a smaller or edited disc) can be judged.

Status: not done. No blank disc and no unit test so far (2026-12-18).

## Before burning

1. Hash the image and keep the hashes next to the disc notes (they identify what was written):
   `sha256sum dataset/High_2019_WE_SC_SL.bin` (PowerShell: `Get-FileHash -Algorithm SHA256`).
2. Look at what it is: `carindb-rs info` (CD-ID 21734, DB-REL 34, size 4,674,752,512 bytes).
3. Run the lint: `discverify lint dataset/High_2019_WE_SC_SL.bin` must print `LINT PASS` (ARCH-0071).
4. The image is 4,674,752,512 bytes, which fits a single-layer DVD-R / DVD+R (4,707,319,808 bytes) with
   32,567,296 bytes spare. Do not use a dual-layer blank: the original is a DVD9 with a layer break
   (`/DVD9/PADDING`), and nothing here has tested the layer layout of a burned copy.

## Burning

- Drive: Dell DW316 (USB). Disc: a DVD-R or DVD+R; use one brand for every attempt and write the brand down.
- Write the `.bin` as a data-mode image of 2048-byte sectors, closed disc, single session, lowest speed the
  drive and the disc allow (2.4x to 4x), no verify-skipping, no "optimise" or "make bootable" options.
  The file is the ISO 9660 volume as it is; the burning program must not add a file system around it.
- Do not edit, trim or re-pad the image. If the burning program reports that it changed the image, stop.

## Read back and compare

1. Read the disc back to a file in a different folder (same drive is acceptable for a first test, a second
   drive is better).
2. Compare the size (4,674,752,512 bytes, or a multiple of 2048 that the program pads; note the exact size) and
   the SHA-256 of the first 4,674,752,512 bytes with the hash of the source.
3. `carindb-rs info --iso <readback>` must show the same CD-ID, DB-REL and root texts as the source.
4. `discverify lint <readback>` must print `LINT PASS`.
5. A file mismatch means a bad burn or a drive that cannot read the disc: burn again at a lower speed or
   on another brand before going to the unit.

## On the unit (BMW, option 0609, probably MK4)

Write down, for each attempt, with date and the disc label:

- Does the unit say anything when the disc is inserted (reading time, message, error text exactly as shown)?
- Does the navigation start, show the map, accept a destination in Italy, compute a route?
- Which map version and date does the unit show in its service or status menu, and does it match
  CD-ID 21734 / DB-REL 34 / data of 2018-04-30?
- Does a scrolled map show every region (France, Germany) or only some?
- Is the behaviour the same after the engine is off and on, and after the disc is ejected and reinserted?
- The unit software release (shown in the service menu) and the part number on the unit's label.

The firmware reading so far (FW-0068, partial) says a disc is accepted when its `BSW-REL` list contains the
unit's release number; the 2019 disc lists `10 11`. That is one reading of one module: a refusal here is a
finding, not an expected outcome.

## What the result means

- Works: the medium, the drive and the burn are fine; start with edits (the lint gate, then a smaller disc).
- Does not work: change one thing at a time (disc brand, speed, DVD+R against DVD-R) before touching data.
  Do not edit `/BIBLIOGR` or the data in the same attempt.
