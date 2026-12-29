# Docs corrections against the evidence registry

Date: 2026-11-28. Scope: `docs/carindb/*.md` and `docs/fw/01-03*.md` (plus an appended section in
`docs/site/CONFLICTS.md`). Not touched: `docs/fw/04-rr-rpmod-edge-record.md`, `evidence/claims/`, `carin/`,
`tools/`, the site pages.

Method: a statement is stated as fact only where a registry claim is `verified`. A conflicting statement without a
verified claim stays but is marked "partial / hypothesis / disputed / open" with the claim ID. No technical content was
added beyond what the registry, the audits or the docs themselves already contain. The registry statuses were read from
`evidence/claims/*.toml`; the evidence runner was not re-run for this pass (the checks need the 4 GB DVD image, and the
claim statuses are the ones recorded by the seed run in `evidence/AUDIT-*.md`).

All files are CRLF; the diffs are small insertions, no file was reflowed. Every relative link in the touched files resolves.

## Changes by file

### `docs/carindb/01-architecture.md`

| Section | Old statement | New statement | Evidence |
|---|---|---|---|
| header | "Status VERIFIED byte-for-byte against NAV_DB_21708 ... Build freely on anything here" | status comes from the registry; checks ran on 21708 only; other discs partial / external | AUDIT arch item 11 |
| 1 (CD box) | CD statements without a source note | note: contributor results and synthetic tests, no CD local | ARCH-0016 partial |
| 1.1 / 1.2 | counts without IDs | IDs added (the hole and `DB_1` end were already correct in this branch) | ARCH-0001, -0002, -0003 |
| 2 | "Each block starts on a 512-byte boundary", "512 B sectors" | sector unit is per disc (512 DVD / 2007 CD, 2048 CD-ID 2952/21594) in the layout, struct and Python comments | AUDIT item 9, ARCH-0004 |
| 2.1 | CF=1 "resolved", "predominant in 0x00,0x15,0x16,0x1C,0x14,0x1D" | decoders verified on 21708; CF=1 occurs only in 0x00, 0x0E, 0x14, 0x15, 0x16, 0x1C, 0x1D, 0x1E; bit-packing is partial | AUDIT item 19, CODEC-0001..0004, ARCH-0005, -0006 |
| 3.1 map | `+0x22` "count (96)", `+0x24` read as BLOCK_ID sector 104 length 31 | `+0x22` named the sub-revision; `+0x24` shown as `{0x68, 31}` descriptor, old reading disputed | AUDIT item 10, ARCH-0009 partial, FW-0009, FW-0011 partial, FW-0038, CONFLICTS C1/C2 |
| 3.1 firmware box | routing engine reads only DB-REL and the RST descriptor; "all other fields never read" | CC-93 hand reading, hypothesis; RR reads `+0x22`; self-contradicting 8-byte-struct note fixed | ARCH-0015 hypothesis, FW-0009 |
| 3.1 BLOCK_MAP | "one entry per type present, 25" | 25 entries (descriptor count) vs 30 types marked disputed | ARCH-0012, CONFLICTS C3 |
| 3.2 | "verified extract" | IDs; "RESOLVED (Dual Module Architecture)" banner downgraded to CC-93 hand reading | ARCH-0010, -0014, -0015, CODEC-0020 partial, FW-0036 hypothesis |
| 3.2.1 | `0x0C` rows (bounding boxes, road parcels, topology), `0x09` rows (4 B / ~488 B), `0x10` S1 20 B vs 40 B; "69 have no block_type assignment" | `0x0C` rows replaced by the city-record reading; `0x09` rows superseded by `u16` pointers / `u32` tile list; `0x10` S1 40 B with the 20 B passage marked disputed; the 69-count marked refuted | AUDIT items 5, 6, 7; ARCH-0031, -0032, -0045, -0048, GEO-0009, CONFLICTS C4/C5 |
| 3.2.1 | `carin/parser/cf1.py`; oracle "on CD-IDs 21708 and 21734" | `carin/parser/cf1/decoder_*.py`; oracle re-run on 21708 only, `0x0E` sampled | AUDIT item 15, ARCH-0046, -0047 partial |
| 4.1, 4.2, 4.3 | no IDs; "On the DVDs it is not checked whether the list matches the codes used" | IDs; the code set equals the categories used on 21708 | ARCH-0017..0021, -0023, -0024 |
| 4.4 | "44 + a pseudo-country europe"; "Checked on all four discs"; firmware multiplies `+0x1C` by 100; COUNTRY_ID "position in the English-name order of ISO 3166" | 44 entries including europe, 43 in the second block; only 21708 re-run; ×100 is a CC-93 reading and the RR copies lengths unchanged; the ISO-order reading is open (6 values compared) | AUDIT items 4, 20; ARCH-0025..0029, -0033, -0053, FW-0003 |
| 4.4.1 / 4.4.2 | `local/tools/*.py` cited as checks; `0x10` S1 "20 B records"; tile header `+84` the parent | marked "not in the repo, counts cannot be re-run"; 40 B; `+84` on DB-REL 22, `+88` on DB-REL 34 | AUDIT item 16, ARCH-0031, -0049..-0051 partial, ROAD-0008, CONFLICTS C11 |
| 4.5 | "Decoded in full on a 2007 CD" only | structure verified on the DVD's own CARINET; published-list comparison and set 17 partial | ARCH-0034 verified, ARCH-0035 partial, TMC-0026, TMC-0027 |
| 4.6 | `0x0C` S1 as administrative hierarchy of OS-9 tree nodes | refuted note in front of the old text | AUDIT item 5, ARCH-0032 refuted, ARCH-0031 |
| 4.7 | "0 failures on both DVDs"; firmware paragraph | only 21708 re-run, 21734 contributor's; IDs; published list not in repo; firmware reader unknown | AUDIT item 13, ARCH-0036, -0037, -0040..-0044, TMC-0001..-0012, FW-0021 partial |
| 5 | "Verified: no character compression"; "where names live": `0x10`, `0x17`, `0x19` odonyms | partial (only some string types read); `0x10` POI names, `0x17` TMC location names, `0x19` no strings | AUDIT item 8, ARCH-0052 partial, ARCH-0041, TMC-0012 |

### `docs/carindb/02-geo.md`

| Section | Old statement | New statement | Evidence |
|---|---|---|---|
| header | "RESOLVED / VERIFIED ... fully solved ... byte-verified" | per-claim statuses; 21708 only | AUDIT item 11, GEO-0001..0004, -0022..-0026, -0028, -0029 |
| 7 | "exactly 2,000,000,000 units" | partial: constant only known to anchor accuracy; 19-city check is the verified part | GEO-0001, -0002, -0003 |
| 7.2 | independent verifications with checkmarks | partial, not scripted | GEO-0005 partial, AUDIT item 21 |
| 7.3 | "layout and lookup on every block of DVDs 21708 and 21734"; param 0 checkmark, param 1 "🟡", trailer "layout of reads ✅" | verified on 21708 only; param 0 partial, param 1 hypothesis, params 2-3 and trailer unknown; "observed in code" marks flagged as hand reading without Ghidra evidence | GEO-0006..-0011, -0013..-0019, FW-0032 partial |
| 7.3 | `carindb-rs xref` result; CD tables | marked not reproducible (Rust decoder dropped); CD-ID labels explained | GEO-0019, GEO-0020 partial, AUDIT item 17 |
| 7.4 | `--cf1-rust` check | marked as needing the removed Rust decoder; 98,304 rule refuted | GEO-0012 refuted, GEO-0013, CONFLICTS C16 |
| 8.1 | "173 distinct names" | no script reproduces it; 2,048,403 records verified | AUDIT item 21, GEO-0022, -0023, -0024 partial |
| 8.1.1, 8.2, 8.3 | unqualified | partial notes | GEO-0025, -0026, -0030, -0031 |
| 8.4 | category table as fact; "alternatives, not composited" | hypothesis notes (S0 structure stays verified) | GEO-0027, -0028, -0029 |

### `docs/carindb/03-road-network.md`

| Section | Old statement | New statement | Evidence |
|---|---|---|---|
| header | "VERIFIED (STEP 2 & 3 complete)", `find_parcel` oracle "as proof", "0x01-0x03 assumed identical" | registry-based banner; `find_parcel` checked a text index; 0x00-0x03 semantics mostly partial | AUDIT road item 6, ROAD-0037..-0039, -0050, CONFLICTS C9 |
| 6.1 | table with `0x0E` S2 "var", early sizes | `0x0E` S2 = 24; note that the early sample is superseded (0x00 15 entries, 0x09, 0x0A, 0x19, 0x1B) | AUDIT item 16, ARCH-0025, -0040, -0041, -0045, -0047, GEO-0009, CONFLICTS C5/C6 |
| 6.2 | "field semantics NOT verified" | superseded pointer to 6.7 | CONFLICTS C9 |
| 6.3 | "access category", "functional class", "bit4 = one-way" discussion, `scripts/test_twin_arcs.py` | kept as history, marked superseded / refuted; script marked absent | AUDIT item 3, ROAD-0041 partial, ROAD-0042 refuted |
| 6.3.1 | "routing is NOT precalculated", "never reads 0x00-0x03" with no marker | refuted marker before the paragraph | AUDIT item 2, ROAD-0052, FW-0024 |
| 6.3.1 | S0/S1/S2 "VERIFIED" from m68k trace / oracle 67/67; `carin/parser/cf1.py`; `decode_s2_coords` STEP 5 checkmark | hand-read / sampled wording; 0x0E field meanings verified from disc data; correct path; `decode_s2_coords` refuted as geometry | ARCH-0047 partial, CODEC-0004, -0011, -0017, ROAD-0038..-0040 |
| 6.4 | "VERIFIED on disc" heading | status note: layout verified, sides partial | ROAD-0045..-0049 |
| 6.5 | 24-byte records; "always 98304 * 2^k" | early values flagged, grid rule refuted | GEO-0011..-0013, -0022 |
| Dual-Graph note | S2 "simplified routing heuristic segments" | struck, refuted | AUDIT item 4, ROAD-0038, -0040 |
| 6.6 | literal `\n` characters; "RESOLVED" BSP / S1 bounding-box text | `\n` fixed; BSP and S1 text marked refuted / superseded | AUDIT item 5, ROAD-0003, ARCH-0045, CONFLICTS C6/C8 |
| 6.7 | "checked on four discs", no per-row status | status summary paragraph naming every ROAD/TMC claim; next-segment pointer may target the sentinel; `rpmod:007d88` ×100 is CC-93, RR copies unchanged; S13 are "marks"; scripts not in repo; `s4_flag18_stats.py` path | AUDIT items 7, 12; ROAD-0001..-0036, -0027, FW-0003, CONFLICTS C10/C11 |

### `docs/carindb/04-cf1-codec.md`

| Section | Old statement | New statement | Evidence |
|---|---|---|---|
| title banner | "RESOLVED ... No remaining ports needed for routing" | registry status; sentence struck; RR-vs-Mk3 open | AUDIT item 12, CODEC-0001..-0004, -0017, -0022, CONFLICTS C13 |
| one-line answer | "1,200 blocks readable" as verification | note that it covers pass 0x14 only; current proof is `oracle_type00` | CODEC-0001, -0004 |
| 9.11.1, 9.11.3 | charmap "identical across all firmwares"; CC-93 defaults | partial notes | CODEC-0015, -0020 partial, ARCH-0014 |
| 9.11.7 | table of "detected" subrel next to superblock `+0x22`; FW claim | explains `+0x22` (0x60) vs `calibrate()` (9); only the 21708 row re-run; instruction-level FW facts cited | AUDIT items 10, 13; FW-0009, -0010, -0011, -0038, CODEC-0011..-0013, CONFLICTS C12 |
| 9.11.8 | "all routing-relevant block types resolved"; `val1 = getbits(13) << 1` | reworded; width is 13 or 15 by subrel | AUDIT items 12, 14; CODEC-0011, -0017 |
| 9.11.9 | check mark; `carin/parser/cf1.py` | partial; `carin/parser/cf1/decoder_0e.py` | AUDIT item 15, CODEC-0017 |
| 9.11.12 | `build/fw/` path | `firmware_extracted/`; registry IDs | CODEC-0005, -0006, -0008, -0016, -0019 |

### `docs/carindb/05-failed-attempts.md`, `06-objectives-roadmap.md`, `07-toolchain.md`, `09-known-discs.md`, `README.md`

| File / section | Old statement | New statement | Evidence |
|---|---|---|---|
| 05 header, 9.12 | codec-only; "98,304 falsified" without ID; `build/cross_iso_type0.pkl` | scope note (9.12 is not a codec finding); IDs; pickle marked not in repo | AUDIT road item 14, GEO-0012, FW-0032, -0033 |
| 06 evidence rules | none | "registry wins" rule and note that checkmarks are authors' marks | WORKPLAN |
| 06 section 2 table | checkmarks on 0x00, 0x01-0x03, 0x07, 0x0A, 0x0B, 0x0C, 0x0E, 0x10, 0x14-0x1E, 0x12, 0x13, 0x17, 0x18, 0x1A/B, CARINET, CF=1 rows | per-row registry status and IDs; `0x17` 56 B on DB-REL 26 added | AUDIT item 18, all ARCH/ROAD/GEO/TMC/CODEC IDs cited in the rows, CONFLICTS C7 |
| 06 section 4 items 3, 6, 9, 13, E16 | param 0 checkmark; "not yet cross-checked against real S10/+0x15 data"; `build/fw/`; "DVDs 21708 and 21734"; old cf1 path | partial; cross-reference to the OSM comparison of the one-way field and the `sub_04e9ac` polarity (returns 1 for `+0x15 == 3`); `firmware_extracted/`; 21708 only; package path | AUDIT road items 1 (roadmap part), 10, 11, 13; FW-0002, -0013, -0014, -0038 |
| 07 | old script names (`cf1_try.py`, `cf1_sweep.py` ...), `scripts/analyze_codec.py`, `build/fw/` | post-reorg names, "no longer in the repo" markers, `firmware_extracted/`, role of verify / probe / export | docs/RENAMES.md |
| 09 | "subrel 9 / 8" in the notes column | superblock `+0x22` vs `calibrate()` kept apart | AUDIT item 9, FW-0038, CODEC-0013 |
| README | per-part status marks; "RESOLVED"; "max observed 70 sectors" | registry counts; "+0x22 read, calibrate derived"; 96 sectors | ARCH-0007, FW-0009, FW-0011, FW-0038 |

### `docs/fw/01-os9-runtime-architecture.md`, `02-dbq-engine-mechanics.md`, `03-firmware-provenance.md`

| File | Old statement | New statement | Evidence |
|---|---|---|---|
| 01 | written as established ("proves", "dummy stub", "0x1F3 = SUCCESS") | status banner: hypothesis | AUDIT road item 15, FW-0036 |
| 02 | "Verified 2026-10-09"; trailing note "the search query is `$203d`" | FW-0034 partial / FW-0035 refuted wording; `$203d` struck, table (`$2035`) wins | FW-0034, -0035, CONFLICTS C15 |
| 03 | "Status VERIFIED"; `build/fw/` path | split status (FW-0022 verified, FW-0023 partial, FW-0024 refuted); `firmware_extracted/` | AUDIT road item 10, FW-0022..-0024 |

### `docs/site/CONFLICTS.md`

Appended section "Resolved in the source docs" with the outcome for C1..C16.

## Items deliberately left open (marked in the text, not decided)

| Item | Why it stays open | Where marked |
|---|---|---|
| Superblock `+0x24` is a `{0x68, 31}` descriptor or a BLOCK_ID (C2) | no registry claim covers either reading | 01 §3.1 |
| BLOCK_MAP has 25 entries but 30 types are present (C3) | settled 2026-12-29: `0x08`, `0x09`, `0x19`, `0x1A`, `0x1B` have no entry (ARCH-0084) | 01 §3.1 |
| `0x00` S3 holds level groups (C7) | semantics in 03 §6.7 have no claim | 06 section 2 table |
| `0x10` S1 record size 20 vs 40 B | GEO-0025 partial, no check of the record size alone | 01 §4.4.1, 3.2.1 |
| COUNTRY_ID "ISO 3166 English-name order" | only six values compared; UN-list hypothesis (issue #26) | 01 §4.4 |
| 13-bit vs 15-bit `val1` on CDs; which of subrel / sector unit selects the width | sub-revision and unit always change together on the four discs; the widths on DB-REL 34 CDs are now verified (CODEC-0032, CODEC-0033), the question stays open there too | 04 §9.11.7 |
| Mk3 vs RR decoder for `0x0E`, `0x29` | CODEC-0022 unknown | 04 banner, 06 item 10 |
| Everything resting on CDs, DVD 21734, 2007 CD, CD-ID 5944 | CDs and contributor discs are not local; DVD 21734 is (`dataset/High_2019_WE_SC_SL.bin`, see `evidence/DISC-COVERAGE.md`); claims partial / external | all files, per claim |
| Layer parameters 1-3, `+0x164` trailer, category codes | GEO-0016..-0018, -0028 | 02 §7.3, §8.4 |

## Needs a decision (maintainer)

1. **C14 / `docs/fw/04`**: §2 says no decoder reads the `+0x18` pass on RR, §9.11.12 / roadmap say pass `0x1B`; also the polarity of `sub_04e9ac` in §20.3 (FW-0013, FW-0014). Not edited here (another agent re-reading it in Ghidra); the roadmap line was corrected.
2. **CC-93 text in `01` §3.2 and `03` §6.3 / §6.7**: kept with markers rather than deleted. Decide whether the superseded passages (BSP tree, FLAGS "access category", `decode_s2_coords`, the 0x0C bounding-box rows) should be removed from the docs now that the registry holds the refutations.
3. **Disc inventory**: `06` says DVD 21734 is "in `dataset/`", and that is correct: 21734 is local. The audits were wrong and are fixed.
4. **Sector-unit wording** in the Python structs of `01` §2.3/§3.3 is still the DVD (512) form apart from the comments; whether to parametrise the example code.
5. **`local/tools/*`, `scripts/test_twin_arcs.py`, `scripts/analyze_codec.py`, `build/*.pkl`**: cited by the docs, absent from the repo. They are marked "not in the repo"; decide whether to restore, port to `tools/`, or delete the citations.
6. **`docs/site/` pages** still draw the old statements and show "DOCS CONFLICT" notes; regenerate them from the corrected docs.
7. **Registry follow-ups** that would turn partial claims into verified ones are listed in `evidence/AUDIT-*.md` ("Claims without a re-runnable proof").
