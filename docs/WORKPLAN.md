# Work plan

Status as of 2026-11-28. This file replaces ad hoc planning: every item is tied to an issue, a claim ID in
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
| D1 | Evidence registry and runner | 227 claims, runner built | `evidence run` result recorded in `evidence/status.json` on a clean checkout, `evidence check` exits 0 |
| D2 | Rust port of the heavy disc checks | in progress (`tools/discverify`) | each ported check agrees with the Python one on DVD 21708 and the claims' `cmd` point at it |
| D3 | `tools/` layout and rename table | done | [`RENAMES.md`](RENAMES.md); old paths removed from docs |
| D4 | Visual documentation | 8 pages + evidence page | `docs/site/status.html` generated from the registry instead of hand-built; light and phone layouts checked |
| D5 | Docs corrected against the registry | started | every item of the three `evidence/AUDIT-*.md` fixed or consciously kept; 16 conflicts in `docs/site/CONFLICTS.md` resolved |
| D6 | Firmware claims re-checked in Ghidra | 3 of ~25 | queue below empty or each item marked `partial` with the reason |
| D7 | Issue triage | proposed, not executed | see below; needs the maintainer's go-ahead before posting or closing anything |
| D8 | Legal and history cleanup (`firmware_extracted/`) | deferred on purpose | decided together with the maintainer, last |

## Issue triage (proposal, nothing posted)

| # | Reading of the thread | Action |
|---|---|---|
| 24 | Documented in `01-architecture.md` §4.2, DVDs checked | close with a summary |
| 18 | Layout and leaf rule confirmed on 2 DVDs and 3 CDs | close with a summary |
| 19 | Layout confirmed; only the 16 constant bytes stay open | close, move the residue to the registry as `unknown` |
| 17 | `0x18` decoded; `0x1A`/`0x1B` decoded; `0x0104`, `0x1000` open, no firmware reader | close, residue to the registry |
| 26 | Mapping holds on 5 discs | add a `COUNTRY_ID` table to `carin/`, then close |
| 6 | Firmware path confirmed, `CarinVolume` reads `+0x22` | ask for the superblock bytes of CD-ID 2952 and 21594, then close |
| 25 | Layout documented; meaning of `+0x0A` and `+0x0C` unknown | needs a firmware reader (Ghidra); stays open |
| 22 | Record and S12 link verified; PR #45 adds the RR matcher and `0x19` finding | review PR #45; the direct S12 to `0x19` link stays open |
| 20 | Spatial index done; layer parameters 2 and 3 and the `+0x164` trailer open | stays open (firmware) |
| PR 45 | No review yet | review, check claims against the registry, merge or request changes |

Unanswered contributor comments (2026-11-05 to 2026-11-26) need a reply; drafts are to be approved by the maintainer first.

## Ghidra queue

All addresses are file offsets in `V_2_RR_0101_BMWC01S_app_sw_bsw2` (Ghidra image base 0, raw container, not auto-analysed).
Done: FW-0011 instruction sequence, FW-0013, FW-0014 (polarity of `sub_04e9ac`, doc fixed).

| Claim | Target |
|---|---|
| FW-0011 | who calls `db_bh_read` `0xa1cf8` and what `s1` is |
| FW-0016 | `sub_0630cc` jump table at `0x173e5c` |
| FW-0018 | the seven `lbu ..., 0xa(base)` loads in `rpmod` (`0x12cea0`, `0x15ada0`, `0x15d874`, `0x15f064`, `0x15f0f4`, `0x1665e0`, `0x176470`): is any of them the speed |
| FW-0020 | `sub_04e56c` (`0x15f25c`), `sub_04757c` (`0x15826c`), `sub_047990` (`0x158680`) |
| FW-0025 | `sub_01fd80` at `0x130b98`..`0x130c60` |
| FW-0026 | the packer at `0x12e604` and `rs_dump` |
| FW-0027 | readers of `+0x1D` bits 4 to 6 |
| FW-0028..0032 | node flags, `gd_bjl`, `vp_man`, S10, the `dbq` `0x21270` reader |
| FW-0021 | the `hdltmc` switch at `+0x2f620` |
| new | readers of `0x07` S2 (issue #25) and the S12 to `0x19` link (issue #22) |

The route-cost function is still unfound (roadmap B.6); the registry marks what is and is not known about it.

## Known hazards (found while building the registry)

- `examples/01_extract_country_network/export_gpkg.py` and `export_geojson.py` call `decode_s2_coords`, whose premise (S2 holds coordinate deltas) is refuted; their geometry is wrong. The function now warns. Fix the examples to use `decode_s2_links` or retire them.
- The CF=1 decoders are qualified on DB-REL 34 DVDs only; DB-REL 22 and 26 are untested for the scale layers.
- Writer claims (`carin/export`, `examples/04`) are proven on disc images and one CNI1 unit, not on a DVD-reading unit.
- `fw/04` carries 45 sections, 3 of which cite a re-runnable script. Treat it as notes until each section has registry claims.
