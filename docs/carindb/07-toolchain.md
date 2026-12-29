# Part 7 — Toolchain Reference

> **Status: 🔧 REFERENCE.** Only scripts under `tools/verify/` that exit non-zero on failure can support a registry claim; `tools/probe/` and `tools/export/` find leads (`docs/RENAMES.md`). The parser library and scripts that produced/verify
> everything in these docs. Paths are relative to the repo root.
>


---

## Library (`carin/`)

| File | Function |
|---|---|
| `carin/parser/iso.py` | ISO 9660 reader (no mount; plain 2048-byte images and raw 2352-byte CD images, Mode 1 or Mode 2 Form 1), `CarinVolume` over `DB_0+DB_1` (DVD, 512-byte unit) or a single `/carindb` (CD, 2048-byte unit), `calibrate()` (detects `subrel`), `CarinBlock`, `find_bbox` (superseded: 98,304 rule, see `02-geo.md` §7.4), `to_wgs84`/`to_carin` |
| `carin/parser/calibration.py` | `GeographicCalibrator` (Levenberg-Marquardt + grid search) |
| `carin/parser/compression.py` | `CompressionAnalyzer`, `LzssSweep`, `sweep_lzss`, `decode_lzw`, `decode_lz4_block`, `entropy`, `plain_prefix`, `score_output` |
| `carin/parser/cf1/` | **CF=1 bit-packing codec** — `decode_block(raw, table, dbrel, subrel, sector_size)` for `0x00`, `0x0E`, `0x14`–`0x16`, `0x1C`–`0x1E`; `decode_ctx` (same, returns the context for oracles); `encode_type0E`; `decode_s2_links` (`0x0E` S2 → `0x00` tile, segment run, house numbers); `probe.py` (per-disc `subrel` detection); parameterized by `RECORD_SIZE_TABLE` — see [`04-cf1-codec.md`](04-cf1-codec.md) |
| `carin/parser/spatial.py` | spatial index `0x07` → `0x08` → `0x09`: `tiles_at(vol, layer, lon, lat)`, `SpatialIndex`, parsers for the layer directory, grid and cell blocks — see [`02-geo.md`](02-geo.md) §7.3 (DB-REL 34 only) |
| `carin/parser/geometry.py` | `road_segments(data, table)`: WGS84 road segments of a decoded `0x00` tile with name, locality, display class; `tile_frame`, `header_bounds` — see [`02-geo.md`](02-geo.md) §8.3 |
| `carin/parser/house_numbers.py` | `segment_house_numbers(data)`: per-segment house numbers of a `0x04` block (two sides, scheme), `tile_block_id`, `run_envelope` = the `0x0E` S2 even/odd summary — see [`03-road-network.md`](03-road-network.md) §6.4 |
| `carin/parser/tmc.py` | TMC locations: `parse_0x17(payload, record_size)` (100 B on DB-REL 34, 56 B on DB-REL 26, read from `RECORD_SIZE_TABLE[0x46]`), `parse_0x18`, `decode_s12` (section 12 triples), `read_locations(vol)`; American longitudes folded to -180..180 |
| `carin/parser/carinet.py` | `CARINET` (own block space): `read_carinet`, `unit_of` (512 or 2048-byte sectors, from the root block), `parse_events` (`0x64`), `parse_texts` (`0x65`), `Event.quantifier` / `.update_class` |

| `carin/export/` | **routable export** of the street-level graph (`0x00`) and its layers: `tiles.parse_tile` (nodes, segments, S10 bans, S11 signposts, S13 marks of one decoded tile; coarse tiles with `level=`), `levels` (coarse segments and the street paths they are made of), `graph.build_graph` (joins tiles through the S6 twins, `components`), `cost.CostModel` (travel time: default speed for category 0, divisor per road type, junction delay), `router.Router` (edge-based Dijkstra with turn bans, for validation), `writers` (GeoPackage, CSV, OSM XML), `readers.read_gpkg` — see [`03-road-network.md`](03-road-network.md) §6.7. Stdlib only |

## Analysis & extraction tools (`tools/`, old-to-new names in [`../RENAMES.md`](../RENAMES.md))

### Geo / records
| Script | Function |
|---|---|
| `extract_anchors.py` | extracts `(name, X, Y)` from `0x16` blocks |
| `calibrate_coords.py` | calibration and residual verification |
| `check_spatial_index.py` | every rule of the `0x07`–`0x09` layout, tile bbox = union of its items, and `tiles_at` at every tile's centre; `--iso`, `--cf1-rust` (CF=1 bbox via `carindb-rs`, which is no longer in the repo, so that option cannot run); exit 0 only with 0 failures |

### CF=1 codec — firmware recovery
| Script | Function |
|---|---|
| `os9_modules.py` | enumerates OS-9/OS-9000 modules (`4AFC`/`4DAD` sync) |
| `m68k_dis.py` | disassembles m68k **in 68040 mode** (required for `BFEXTU`) |
| `mips_dis.py`, `mips_graph.py`, `mips_func.py` | MIPS disassembler, call graph, annotated dump (default firmware: Mk3 `bsw_load`, override with `CARIN_FW2`) |
| `mips_listing.py` | full listing of one MIPS module with functions split and `$fp` call targets resolved (used for RR `rpmod`) |
| `rr_cf1_dispatch.py` | BLOCK_TYPE → CF=1 decoder table of a MIPS `db_pub` (RR `bsw2`), from the jump table in `sub_002a48` |
| `fw_xref.py` | xref of PC-relative constant strings |
| `os9_data.py` | static data area, resolves `a6` references |
| `fw_arch_detect.py` | detects module CPU architecture |
| `extract_firmware.py` | re-extracts codec-bearing firmwares from `NAV_SW(v32).iso` |
| `fw_hunt_charmap.py` | searches for the 42-byte codec charmap across a firmware ISO |
| `cf1_defaults.py` | extracts default layout table from firmware |
| `superblock_layout.py` | extracts `RECORD_SIZE_TABLE` from disc superblock |
| `cf1_charmap.py` | extracts text-decoder character table |

### CF=1 codec — decode & validate
| Script | Function |
|---|---|
| `layout_probe.py` (was `cf1_layout_probe.py`) | inspects real CF=0 blocks to infer layout |
| `decode_one_block.py` (was `cf1_try.py`) | decodes a single block, prints descriptor |
| `validate_decoder.py` (was `cf1_validate.py`) | structural + text oracles on selected blocks |
| `decode_sweep.py` (was `cf1_sweep.py`) | batch decodes, reports success rate (1,200/1,200 on type `0x00`) |

### Routable export
| Script | Function |
|---|---|
| `export_routable.py` | `python3 tools/export/export_routable.py carindb --bbox LON0 LAT0 LON1 LAT1 --out build/region [--layers house_numbers,coarse] [--speed-model m.json] [--jobs N] [--sector-size 512]`: tiles chosen by header bounds and decoded by all cores (`--jobs`), graph written as `region.gpkg` (tables `nodes`, `edges`, `restrictions`, `signposts`, `marks`, `coarse_edges`), `region_*.csv` and `region.osm` (for `osrm-extract`; Valhalla needs `osmium cat` first). Layers: S11 signposts and S13 marks (always), `0x04` house numbers and the coarse levels `0x01`–`0x03` (`edges.level`). Reads an ISO or a bare `carindb`, probes the sector unit; region-sized only (a whole disc does not fit in a few GB) |

### Road-network oracles (STEP 2, 3 & 4)
| Script | Function |
|---|---|
| `oracle_type0e.py` | STEP 2 oracle — S0/S1/S2 structural invariants on `0x0E` CF=1 blocks; 10/10 PASS |
| `oracle_type0e_s0.py` | STEP 2 oracle — S0 field statistics (A monotone, B block-constant, D pointer validity) |
| `oracle_scale_layers.py` | structural oracle for `0x14`–`0x16`, `0x1C`–`0x1E`, any CF; qualified on all CF=0/2 blocks of 21708/21734, all CF=1 pass (`04-cf1-codec.md` §9.11.11); the registry runs its Rust port `discverify oracle-scale-layers` |
| `check_house_numbers.py` | `0x04` layout (tile link, one 10-byte record per S4 segment, `f4` scheme) and `0x0E` S2 ranges vs the `0x04` envelope; 98.8% on 21708 (`03-road-network.md` §6.4) |
| `compare_scale_layers.py` | CF=1 vs CF=0/2 distributions of the scale layers (codes, records per section) |
| `find_parcel.py` | **STEP 3** — `find_parcel(vol, X, Y) → sector`; builds/loads spatial index from S2 anchors (superseded in meaning: S2 anchors are linked `0x00` tile centres; the disc's own index is `0x07`–`0x09`, roadmap A3) |
| `check_tmc_locations.py` | `0x17` chain, `0x18` index, pointers, links, prev/next symmetry; `--s12` checks the section 12 link and its geometry; the registry runs its Rust port `discverify tmc-locations` |
| `check_carinet.py` | `CARINET` structure, per-set coverage; `--carindb` compares the `0x0A` `LANGUAGE` ids with the text sets |
| `oracle_find_parcel.py` | STEP 3 oracle — 10/10 PASS 2026-09-19; samples blocks Albania→Austria |
| `oracle_encode_type0e.py` | **STEP 4** oracle — `encode_type0E` round-trip: raw→decode→encode→decode, compare `[4:]`; 10/10 PASS 2026-09-19 |

### Registry checks in Rust (`tools/discverify`)
The disc scans the evidence registry runs are Rust subcommands (fast, low memory, no Python); the Python scripts stay in `tools/verify/` and `evidence/checks/` as the reference each port was compared with line by line on DVD 21708 and 21734. Build: `cargo build --release --manifest-path tools/discverify/Cargo.toml`; usage, timings and faithfulness notes in [`tools/discverify/README.md`](../../tools/discverify/README.md), the claim-to-command table in [`tools/discverify/PORTING.md`](../../tools/discverify/PORTING.md).

| Subcommand | Python reference |
|---|---|
| `layout`, `system-blocks`, `frame-poi`, `subrel` | `evidence/checks/arch_dvd_layout.py`, `arch_system_blocks.py`, `geo_frame_poi.py`, `codec_subrel.py` |
| `tmc-index [--geometry]` | `check_tmc_index.py` |
| `tmc-locations [--s12 --stride N]` | `check_tmc_locations.py` |
| `oracle-type00`, `oracle-scale-layers` | `oracle_type00.py`, `oracle_scale_layers.py` |
| `tile00-relayout` | `check_tile00_relayout.py` (`Tile00` parse/build/check and the CF=1 encoder, `tile00.rs` / `enc00.rs`; no coarse tiles) |
| `road-0e-links`, `house-numbers` | `road_0e_links.py`, `assert_house_numbers.py` + `check_house_numbers.py` |
| `poi-patch` | none; was the `0x06` layer of an image changed after mastering (ARCH-0105..ARCH-0107) |

`layout`, `system-blocks` and `frame-poi` need a profile of the disc (`src/profile.rs`: 21708, 21734, 21729, 21730, 21735). `--expect-fail NAME=N` pins a measured exception of one disc without loosening the rule for the others (`tools/discverify/README.md`).

### Registry checks on CDs (Python, `evidence/checks/`)
`discverify` has no raw-image reader and no profile for a CD, so the CD claims (ARCH-0077..0087, CODEC-0031..0033, ROAD-0056..0058, TMC-0031, TMC-0032) run Python scripts. All take the `.img` of a CloneCD set as it is, e.g. `uv run python evidence/checks/cd_layout.py dataset/GBR_IR_13_14.img --cd-id 21462`.

| Script | Function |
|---|---|
| `cd_layout.py` | raw sector mode, PVD / `BIBLIOGR` / `ABSTRACT` identity, sector unit, block chain, system blocks at sectors 0..4, `0x13` |
| `cd_countries.py` | `0x0A` country records and their copy in `0x07` SECTION_2 |
| `sb_lists.py` | superblock lists against the blocks on the disc: `RECORD_SIZE_TABLE`, `BLOCK_TYPE_LIST`, `BLOCK_MAP`, `+0x2C`, coverage boxes; CD or DVD |
| `subrel_links.py` | the CF=1 sub-revision, decided by the section 6 neighbour references of `0x00` and the S2 links of `0x0E` under subrel 8 and 9; CD or DVD |
| `road_s4_graph.py`, `road_0e_links.py`, `assert_house_numbers.py`, `tmc_record_size.py`, `tools/verify/check_carinet.py` | the DVD checks, unchanged for DVDs |

Two ignored `cargo test` cases replay Python results on byte-mutated blocks and tiles (`tools/discverify/tests/*_fixture.py`) so the failure branches are compared too.

### Codec analysis (historical — negative results, see [`05-failed-attempts.md`](05-failed-attempts.md))
| Script | Function |
|---|---|
| `analyze_codec.py` | analysis of CF=1 codec on real ISO blocks (no longer in the repo: `docs/RENAMES.md` has no new path) |
| `find_pairs.py` | scans DB for plaintext/ciphertext pairs (identical bbox, differing CF) — outcome: none (no longer in the repo) |

## Firmware listings (`docs/fw/`)

Disassembled, annotated decoders so transcription can resume without redoing the RE:

| File | Content |
|---|---|
| `m68k_pbp_decoders.asm` | CC-93 `pbp` decoders (m68k, DB-REL ≤ 22) |
| `mips_decode_type00.asm` | DB-REL 34 `decode_type00` (`db_pub`, MIPS) |
| `mips_primitives.asm` | `getbits`/`bits_init`/`copy_*` primitives |
| `mips_dec_A.asm`, `mips_dec_B.asm` | section decoders |
| `mips_dec_text.asm` | text decoder |
| `pbp_0x0E_decoder.asm` | type `0x0E` parcel decoder — S0/S1/S2 write traces complete (2026-09-19; a CC-93 hand-read listing, a reading aid and not registry evidence) |
| `rr_rpmod_edge_unpack.asm` | **RR** (DVD unit) `rpmod`: S4 segment → edge record, S10/S12 range helper, DB-REL getter — see [`../fw/04-rr-rpmod-edge-record.md`](../fw/04-rr-rpmod-edge-record.md) |

The `mips_*` decoder listings were traced on Mk3; the m68k ones (and `dbq/`, `rpmod/`) are CC-93. Which platform reads which disc: [`../fw/03-firmware-provenance.md`](../fw/03-firmware-provenance.md).

## Example invocations

```bash
python3 tools/probe/extract_anchors.py --out build/cities.pkl --names paris london roma
python3 tools/probe/calibrate_coords.py
# python3 scripts/analyze_codec.py --type 0x1E --count 1   (script no longer in the repo)

# CF=1 pipeline
python3 tools/common/superblock_layout.py      dataset/NAV_DB_21708.ISO   # RECORD_SIZE_TABLE
python3 tools/firmware/cf1_charmap.py    <firmware>                 # 42-byte charmap
python3 tools/probe/decode_sweep.py      --type 0x00 --count 1200   # batch decode + validate

# road geometry as GeoJSON (by sector or WGS84 window)
python3 tools/export/extract_road_geometry.py dataset/NAV_DB_21708.ISO build/roads.geojson --window LON0 LAT0 LON1 LAT1

# RoadRunner route planner listing
python3 tools/firmware/extract_firmware.py
python3 tools/firmware/mips_listing.py firmware_extracted/V_2_RR_0101_BMWC01S_app_sw_bsw2 rpmod build/rr_rpmod.asm
```

## Build artifacts

| File | Content |
|---|---|
| `build/cities.pkl` | extracted city anchors for calibration |
| `build/cross_iso_type0.pkl` | bbox → (sector, length, cf) map for both editions (cross-edition method, [`05-failed-attempts.md`](05-failed-attempts.md) §9.10) |
| `dataset/parcel_index.npz` | spatial index of all 74,247 `0x0E` parcels — int64 array `[sector, x_min, y_min, x_max, y_max, cx, cy]`; auto-generated by `find_parcel.py` on first call (~150 s build time) |
