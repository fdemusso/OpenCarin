# Writer design: a reduced DVD image from DVD 21734 (design only, nothing implemented)

Status 2026-12-18. Goal: an image of `dataset/High_2019_WE_SC_SL.bin` (CD-ID 21734, DB-REL 34) with some countries removed, for a
later burn on DVD-R / DVD+R. No blank disc and no drive exist, so everything is judged with the tools; the result is a candidate, never a
disc "that works". Labels used below: **[measured]** a command in this repo printed it, **[read]** taken from the code or the docs and not
re-run for this note, **[open]** not known.

## 1. What can be removed without rebuilding structures

Only whole blocks, and only a closed set: a block may go when everything that points at it goes too. Every pointer is a `BLOCK_ID`
(`sector << 8 | length`), some also carry an offset into the target (offset-level), which the lint does not see.

| Block | Pointed at by | If it disappears |
|---|---|---|
| `0x0A` country record (S1/S0/S3) | `0x0B` (letter index: block, S0 offset, count), firmware by `COUNTRY_ID` | `0x0B` counts and offsets shift; lint `0x0A -> 0x0D` and `0x0B` checks [read] |
| `0x0D` city trie | `0x0A` S1 `CITY_TRIE`, inner `0x0D` | `0x0A` S1 names a missing block (lint: `0x0A country -> 0x0D`, 86 refs [measured]) |
| `0x0C` city | `0x0D` leaves | `0x0D` leaf dangles (35,765 refs [measured]) |
| `0x0F` road trie | `0x0C` city record | `0x0C` record dangles (1,975,140 [measured]) |
| `0x0E` street block | `0x0F` leaves | `0x0F` leaf dangles (7,036,723 [measured]) |
| `0x11` / `0x10` POI trie / parcel | `0x0A` S3, `0x0C` S3/S5, `0x11` inner; `0x06` -> `0x10` | dangling (6,750,734 + 256 + 4,373,523 [measured]); `0x06 -> 0x10` is checked by `frame-poi` [read] |
| `0x00` tile | `0x0C` centre (1,765,435), `0x0E` S2 with offset and count (61,069,081), `0x04` (88,325), `0x09` cells, neighbour S6 twins with offset, parent at `+0x58`, `0x03` S8, `0x10` S4 with offset, `0x17` | block-level: lint `0x0E S2 link`, `0x0C centre tile`, `0x04 -> 0x00`; the rest only the spatial-index check or nobody [read] |
| `0x04` house numbers | the tile (reverse of `+0x0C`) | nothing points at it by BLOCK_ID [read]; one per tile |
| `0x09` / `0x08` grids | `0x08` entries, `0x07` layer directory (12 slots), BLOCK_MAP index field | spatial-index check: every tile of a layer must be reached, items must tile its bbox [read] |
| `0x14`-`0x16`, `0x1C`-`0x1E` layers | `0x08` grids, BLOCK_MAP first/last | no link to a country; 172 MiB [measured, `10-country-space.md`] |
| `0x07` S2 (43 records), S1 (13 TMC tables), `0x18` | by `COUNTRY_ID` / table id, not by BLOCK_ID; S1 -> `0x18` is checked | drop the record; the order of the others is a rule nobody knows (ARCH-0065) |

Things this note cannot say: what points at `0x19` and `0x17` per country (open, TMC-0025), and which readers on the unit follow the
offset-level links.

**Measured closure (2026-12-18, `discverify closure --keep it,fr,de`, DVD 21734).** Removable = reached only by dropped countries:
134,630 blocks, 1,416.5 MiB (`0x00` 667, `0x0E` 532, `0x10` 110, `0x04` 53, `0x0C` 32, `0x0F` 15, `0x11` 8; 0.3 MiB of it is estimated by position);
2,108.6 MiB stay. **The set is not closed**: blocks that stay hold BLOCK_IDs of removable blocks, many times the chance level
(big-endian hits against the little-endian null model, source -> target): `0x06 -> 0x10` 2.6 M hits in 5,294 blocks, `0x0C -> 0x11 / 0x0F / 0x00`
(0.8 M / 0.27 M / 0.2 M: mixed city blocks that also hold dropped countries' cities), `0x03 -> 0x00` (S8 of coarse tiles that span countries),
`0x17 -> 0x00`, `0x10 -> 0x00 / 0x0E`, `0x09 -> 0x00` (grid cells), `0x0E -> 0x0E / 0x00`, `0x0F -> 0x0E`, `0x11 -> 0x10`, `0x0D -> 0x0C`. So "whole blocks
only" is not enough: either the mixed and unattributed blocks are edited record by record (the editor exists only for `0x00`), or the removed blocks become
fillers and the survivors keep pointers into empty blocks, which is wrong at offset level (a `0x0C` city record names an offset and a count in its `0x0F`).
The lists: `closure --list out.csv`; the numbers are block-level only and one run of the tool, not yet a registry claim.

## 2. Layout: compact or leave holes

The chain is one sector space per file (DB_0 4,194,226 sectors, DB_1 begins at `0x400000`), 365,339 blocks cover 7,219,401 of 7,219,401
sectors [measured, lint]. The lint requires no gap and no overlap, so a removed block must be replaced by something.

**Compacting** rewrites every `BLOCK_ID` that names a moved block. Counted places: 83,307,204 references in eight types [measured], plus
the ones in `0x00` tiles (S6, S8, `+0x58`, S10), `0x09`, `0x08`, `0x10` S4, `0x06`, `0x17`, `0x19`, BLOCK_MAP, superblock. In CF=1 blocks: `0x00`
has an encoder (round trip, never bit-identical, CODEC-0027); `0x0E` CF=1 (642 blocks) has none in Rust, only `encode_type0E` in Python (CODEC-0028).
The scale layers `0x14`-`0x16`, `0x1C`-`0x1E` (14,225 CF=1 blocks) hold no BLOCK_ID of a data block that a test can see (CODEC-0029, partial: full BLOCK_IDs only),
so they are pointed at (grids, BLOCK_MAP) but need no rewrite and no encoder. Compaction therefore needs the `0x0E` encoder ported plus the rewrite of every
reference above, and the survivors that point into removed blocks (section 1) fixed first. Verdict: **still not in this phase**, but no longer blocked by a missing encoder for the layers.

**Holes**: the removed block keeps its `BLOCK_ID`, type and length. Its header is kept and the body is the smallest valid empty body of that
type. Then the chain, the length check and the reference type check still hold [read from `lint.rs`: the chain looks at the header only,
`refer` at type and length]. Not run yet; it is the first test of step 3.
- The `layout` oracle compares CF=1 counts per type with a profile of the image (`H` check, not skipped by `--no-counts`): replacing a
  CF=1 tile by a CF=0 filler changes it, so the writer must also emit a derived profile. A type `0x05` filler fails `H`.
- The spatial-index check wants every tile reached and the bbox kept: the filler tile keeps its header and bbox.
- Offset-level references from surviving blocks into an emptied block are not seen by the lint (S6 twins at the border, `0x10` S4,
  `0x17`). Step 3 therefore needs a read-only **closure report** first: references from outside a block set into it, by type.
- Space: **the image does not get smaller**. The image is 4,674,752,512 bytes and a single-layer DVD-R holds 4,707,319,808, 32,567,296
  spare [measured, `carindb-rs info`]. Removal is not needed to fit; it only makes reusable room for later additions, and only as free
  runs of the length of the blocks removed. What a unit does with an empty block is open.

## 3. Removing one country coherently

Two levels, decided together with the user:

- **L1, names only.** Delete the country in `0x0A` (S0, S1, S3 records; S3 offsets and counts of the later countries shift), fix the `0x0B`
  letter records, drop its `0x07` S2 record, and its S1 TMC tables and the matching country name if it has them. All blocks stay and the lint
  still passes (they are only unreachable by name). Frees nothing. The roads stay in the map and routable; whether the unit shows the
  country's name in search and what it does with an orphan table is open. `0x0A` and `0x0B` are CF=2 / CF=0 and re-encode bit for bit.
- **L2, blocks.** The closure of the country from the `country-space` attribution (`0x0D` -> `0x0C` -> `0x0F` -> `0x0E` -> `0x00` / `0x04`,
  `0x11` -> `0x10`) turned into fillers, plus L1. Border tiles are in two closures; `country-space` lists 31 MiB as shared and estimates the
  tiles no street links to (775 sectors). The 415 MiB not attributable (scale layers, `0x06`, `0x01`-`0x03`, TMC `0x17`/`0x19`, grids) stay as
  they are: a layer that covers the area would have to be rebuilt, and 0x14-0x16 / 0x1C-0x1E CF=1 cannot be written. Not done here.

What I do not know how to do: rebuild the grids and layers for a smaller area, drop a country from the scale layers, repair the border
twins (S6), decide what `0x17`/`0x19` belong to which country, and anything about the unit's behaviour.

## 4. File system

The `.bin` is plain ISO 9660 (no Joliet, no Rock Ridge, no `;1` in names), PVD at sector 16, terminator at 17, L path table at 18, M at 19,
root at 20, `/DB` 22, `/DVD9` 23, `/TPD` 24 [measured with `od`]. PVD +80 holds the volume size, 2,282,594 sectors (0x0022D462 both-endian), and
+40 the volume id `NAV_DB_21734` (the unit tests its `NAV_DB` start, FW-0068; never touch it). Files by LBA: `/BIBLIOGR` 477742, `/DB/DB_0` 477743
(2,147,443,712 bytes, not a multiple of 2,048), `/DB/DB_1` 1,526,300 up to the last sector of the volume [measured], so DB_1 ends the image.
- Same size (the hole approach): no file system byte changes. Output = input outside the data of DB_0 / DB_1.
- DB_1 shrinks: DB_1 record length (+10, both-endian) and PVD volume size (+80) change, the file is cut. Path tables do not change (they list
  directories only).
- DB_0 shrinks: leave a gap before DB_1 (valid ISO, DB_1 stays where it is) or move DB_1 (copy 1.5 GB, patch its LBA at +2 and the volume size).
- Grows beyond its extent: DB_1 has to move. A new image over 4,707,319,808 bytes does not fit single layer; a dual-layer blank was never
  tested (`STEP0-burn-unmodified.md`).
- `BIBLIOGR` (`CD-ID 21734`, `DB-REL 34`, `BSW-REL 10 11`) and the volume id are left untouched.

## 5. Test plan without hardware

1. **Identity**: model the image as ISO prefix + DB_0 blocks + DB_1 blocks + rest, write it out, compare SHA-256 with the source. CF=2 re-deflates
   bit for bit (CODEC-0026), CF=1 is copied. Any differing byte is explained or the step fails.
2. **Block replaced by itself**: CF=2 only: hash identical. CF=1 `0x00` through `encode_type00`: not bit-identical, so the test is: decode equal, fits
   its sectors, lint PASS (a different claim, no hash).
3. **Filler**: one unreferenced block (closure report, zero incoming references) becomes a filler: lint PASS or the failing check is a result.
4. **L1** for a tiny country (`va` 0x0e5, `mc`, `gi`, then `sm` 0x0b7): lint PASS, and `country-space` equal for every other country row; the table
   differs only by the removed row.
5. **L2** for the same country only if the closure report has no dangling reference; otherwise stop and report.

New claims go in `architecture.toml` (ARCH-0072 on) and `codec.toml` (CODEC-0029 on), each with a command in the registry; whatever needs a unit
stays `partial`.

## Questions before step 2

1. Which countries to keep or drop (COUNTRY_ID or ISO), and is a name-only removal (L1) acceptable as the goal, or is L2 required?
2. Agreed that compaction is out of scope and holes with fillers are the approach?
3. Fillers keep the image the same size: is a smaller file wanted at all (it only matters for additions)?
