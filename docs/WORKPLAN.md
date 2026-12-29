# Work plan

Status as of 2026-11-28 (end of the reorganisation sprint). This file replaces ad hoc planning: every item is tied to an issue, a claim ID in
the [evidence registry](../evidence/README.md), or a deliverable with a definition of done. The long
prose roadmap stays in [`carindb/06-objectives-roadmap.md`](carindb/06-objectives-roadmap.md); when the two
disagree, the registry wins.

## Principles

1. **Evidence decides.** A statement is `verified` only if a command in `evidence/` reproduces it on every disc in its scope.
2. **Scope is part of the claim.** Almost everything is verified on DB-REL 34 DVDs only; DB-REL 22/26 discs differ (sector unit, `0x17` record size, `subrel`).
3. **Firmware is read in Ghidra on the real module.** Hand-disassembled text (`dbq/`, `rpmod/`, `docs/fw/*.asm`) is a reading aid, never proof. CC-93 (CD) alone is at most `partial` for DVD behaviour.
4. **Long-running tools are Rust** (`tools/evidence`, `tools/discverify`, `carindb-rs`); Python is for small scripts.
5. **English everywhere** in the repository.

## Deliverables

| # | Deliverable | State | Definition of done |
|---|---|---|---|
| D1 | Evidence registry and runner | done: 294 claims, 296 checks pass on DVD 21708 and DVD 21734 | `evidence run` result recorded in `evidence/status.json` on a clean checkout, `evidence check` exits 0 |
| D2 | Rust port of the heavy disc checks | done: `oracle-scale-layers`, `tmc-locations` and `tile00-relayout` replace the last three 40-50 s Python checks (7 s, 2 s, 3 s); no Python check in the registry runs longer than 20 s | each ported check agrees with the Python one on DVD 21708 and the claims' `cmd` point at it (`tools/discverify/PORTING.md`, third batch) |
| D3 | `tools/` layout and rename table | done | [`RENAMES.md`](RENAMES.md); old paths removed from docs |
| D4 | Visual documentation | done: 9 pages, registry summary and evidence page generated, light/dark contrast and 375 px width checked | sections 1 to 3 of `status.html` stay a legacy restatement of the roadmap, flagged on the page |
| D5 | Docs corrected against the registry | done; scripts named by the docs but absent from the tree stay cited with a "not in the repo, cannot be re-run" marker on purpose (provenance kept, nothing relies on them) | every item of the three `evidence/AUDIT-*.md` fixed or consciously kept; 16 conflicts in `docs/site/CONFLICTS.md` resolved |
| D6 | Firmware claims re-checked in Ghidra | queue worked through; A\* route cost found (`FW-0054`–`FW-0058`, `FW-0019` refuted) | queue below empty or each item marked `partial` with the reason |
| D7 | Issue triage | #24, #18, #19, #17 closed; the rest waits for the maintainer | see below; needs the maintainer's go-ahead before posting or closing anything |
| D8 | Legal and history cleanup (`firmware_extracted/`) | deferred on purpose | decided together with the maintainer, last |

## Writer track (2026-12-18, branches `work/italy-disc-prep`, `work/writer-minimal`)

Goal: a disc a real unit accepts. Nothing has run on a unit and there is no blank disc yet; this is what could be done without one.

| # | Item | State |
|---|---|---|
| W1 | `discverify repack`: can every block be written again from decoded content | done: CF=0 and CF=2 bit-identical (CODEC-0026), CF=1 `0x00` round-trips through the project's own decoder and fits, never bit-identical, worst fill 0.9992 (CODEC-0027); no encoder for CF=1 `0x0E`, `0x14`-`0x16`, `0x1C`-`0x1E` in Rust (CODEC-0028) |
| W2 | Space per country | done, table in [`carindb/10-country-space.md`](carindb/10-country-space.md): `discverify country-space` (ARCH-0069, ARCH-0070 partial); table in the report, not a decision which countries to drop. Open: attribution of `0x01`-`0x03`, `0x06`, layers, `0x17`/`0x19` |
| W3 | Disc linter | done: `discverify lint` passes on both DVDs (ARCH-0071). It has no profile for a new CD-ID (`layout` compares with the known ones); 21729, 21730 and 21735 have one since 2026-12-29, the lint fails on them |
| W4 | What the unit checks on a disc | read in RR bsw2 (partial): PVD volume id must start `NAV_DB`, then `/BIBLIOGR` `DB-REL` / `BSW-REL` accept rule, errors 5 and 6 (FW-0068, FW-0070); CD-ID is read and stored, not compared in the code read (FW-0071); older-edition refusal not found (FW-0069 unknown). Reply path read (FW-0072): errors 5 / 6 go back as a reply to message 8, no write to disc or storage in that path. Next: the sender of message 8 in another module, the second module copy |
| W5 | Step-0 procedure | written: [`STEP0-burn-unmodified.md`](STEP0-burn-unmodified.md); waits for a blank disc |
| W6 | Writer for an edited disc (drop countries, re-layout, rebuild the 0x08 grids and the BLOCK_MAP) | design in [`carindb/11-writer-design.md`](carindb/11-writer-design.md) (holes and fillers, compaction ruled out for now). Done: `discverify write-image` rewrites both DVDs byte for byte in copy and recode mode (ARCH-0072); `refs.rs`, Rust port of `refs.py` (CODEC-0030, synthetic cases only); CF=1 `0x0E` holds tile BLOCK_IDs, the scale layers none that a test sees (CODEC-0029). `discverify closure --keep it,fr,de`: 1,416.5 MiB removable, but blocks that stay still point into them (`0x06`, mixed `0x0C`, `0x03` S8, `0x09`, `0x17`): the set is not closed (ARCH-0073). Next: record-level edit of the mixed blocks or fillers with the offset hazard, the allocator, an editable `Tile00` in Rust; Italy 2026 from OSM (extract downloaded, delta study not done) |

## Issue triage (proposal, nothing posted)

| # | Reading of the thread | Action |
|---|---|---|
| 24 | Documented in `01-architecture.md` §4.2, DVDs checked | close with a summary |
| 18 | Layout and leaf rule confirmed on 2 DVDs and 3 CDs | close with a summary |
| 19 | Layout confirmed; only the 16 constant bytes stay open | close, move the residue to the registry as `unknown` |
| 17 | `0x18` decoded; `0x1A`/`0x1B` decoded; `0x0104`, `0x1000` open, no firmware reader | close, residue to the registry |
| 26 | Mapping holds on 5 discs | add a `COUNTRY_ID` table to `carin/`, then close |
| 6 | Firmware path confirmed, `CarinVolume` reads `+0x22` | ask for the superblock bytes of CD-ID 2952 and 21594, then close |
| 25 | Layout documented; meaning of `+0x0A` and `+0x0C` unknown; no reader of `0x07` S2 in RR `rpmod` (`FW-0062`–`FW-0064`, `fw/04` §22) | low priority: S2 is a compact copy of four `0x0A` fields (`ARCH-0063`..`ARCH-0065`, `+0x0A` = `LEFT_HAND`), no firmware reader needed to read the data; the two loader copies (`0x44fbc`, `0xd86fc`) have no S2 reader either (`FW-0065`); next: the `0x0A` country record reader |
| 22 | Record and S12 link verified; PR #45 adds the RR matcher and `0x19` finding | review PR #45; the direct S12 to `0x19` link stays open |
| 20 | Spatial index done; layer parameters 2 and 3 open; the `+0x164` trailer is read by rpmod `0x1774f0` as eleven two-bit yes / no / not-stated fields plus an optional `BLOCK_ID` at `+0x168` (`FW-0066`, `FW-0067`, `ARCH-0067`), what they switch is open | stays open (firmware): follow the record built by `0x1774f0` to its consumers |
| PR 45 | No review yet | review, check claims against the registry, merge or request changes |

Unanswered contributor comments (2026-11-05 to 2026-11-26) need a reply; drafts are to be approved by the maintainer first.

## Ghidra queue

All addresses are file offsets in `V_2_RR_0101_BMWC01S_app_sw_bsw2` (Ghidra image base 0, raw container, not auto-analysed).
Done: FW-0011 instruction sequence, FW-0013, FW-0014 (polarity of `sub_04e9ac`, doc fixed).

| Claim | Target |
|---|---|
| FW-0011 | who calls `db_bh_read` `0xa1cf8` and what `s1` is |
| FW-0016 | `sub_0630cc` jump table at `0x173e5c` |
| FW-0018 | Done for all 9 immediate `lbu ..., 0xa(base)` sites (`FW-0046`/`FW-0047` + `FW-0059` `shm_dynamic_db` + `FW-0060` `0x07` `SECTION_1`); remains `partial` only pending a variable-register-offset sweep |
| FW-0020 | `sub_04e56c` (`0x15f25c`), `sub_04757c` (`0x15826c`), `sub_047990` (`0x158680`) |
| FW-0025 | `sub_01fd80` at `0x130b98`..`0x130c60` |
| FW-0026 | the packer at `0x12e604` and `rs_dump` |
| FW-0027 | readers of `+0x1D` bits 4 to 6 |
| FW-0028..0032 | node flags, `gd_bjl`, `vp_man`, S10, the `dbq` `0x21270` reader |
| FW-0021 | the `hdltmc` switch at `+0x2f620` |
| new | readers of `0x07` S2 (issue #25): none in `rpmod` nor in the two loader copies (`FW-0062`–`FW-0065`, `fw/04` §22). The S12 to `0x19` link (issue #22) is still open |
| new | `0x07` trailer and layer-record readers: decoded in `rpmod` (`FW-0066`, `FW-0067`, `fw/04` §23); consumers of the `0x1774f0` record and the jump-table reader `0x176888` still to do. The two editions compared: `discverify editions` (`ARCH-0066`..`ARCH-0068`) |

Open after DVDs 21729, 21730 and 21735 were added (`evidence/DISC-COVERAGE.md`):

- Run `discverify poi-patch dataset/High_2019_WE_SC_SL.bin` (seconds, read only). It decides whether 21734 was changed after mastering like the image of 21735 (`ARCH-0107`, hypothesis). If so, `ARCH-0059`, `GEO-0034`, `GEO-0035` and `GEO-0037` describe that change and not the 2019 edition.
- `discverify lint` as a whole fails on all three: the census names a column by chance on 21729 and 21735 (`ARCH-0104`), and 21730 and 21735 break two rules in known places (`GEO-0044`, `CODEC-0036`).
- `Tile00::parse` rejects tiles whose S2 record holds 4 at `+6` (section below in `evidence/DISC-COVERAGE.md`), so `tile00-relayout` fails on 21730 and 21735.

The A\* route-cost and heuristic pipeline (`0x156fb0`, `0x15768c`, `0x16133c`, `0x13e814`, `0x161cf0`, `0x161e3c`, `0x162014`) is now traced in `docs/fw/04-rr-rpmod-edge-record.md` §21 (`FW-0054`–`FW-0058`, `FW-0061`, `FW-0019` refuted); GOT slots `gp[-0x7f40]` / `gp[-0x7f58]` are external OS-9 library imports outside `rpmod`, and all `lbu 0xa(base)` sites (`0x1665e0` → `shm_dynamic_db`, `0x176470` → `0x07` `SECTION_1`) are resolved (`FW-0059`, `FW-0060`).

## Known hazards (found while building the registry)

- `examples/01_extract_country_network` exported wrong geometry (it relied on `decode_s2_coords`, a refuted premise). Moved to `legacy/superseded/`; `decode_s2_coords` now warns.
- The CF=1 decoders are qualified on DB-REL 34 only (DVDs, and since 2026-12-29 the eleven 2013/14 CDs with sub-revision 8); DB-REL 22 and 26 are untested for the scale layers.
- Writer claims (`carin/export`, `examples/04`) are proven on disc images and one CNI1 unit, not on a DVD-reading unit.
- `fw/04` carries 45 sections, 3 of which cite a re-runnable script. Treat it as notes until each section has registry claims.
