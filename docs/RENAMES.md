# Renames: `scripts/` to `tools/`

Produced by the 2026-11 reorganisation. `scripts/` was grouped by area (`geo`, `routing`, `codec_cf1`) which
mixed three different jobs. `tools/` is grouped by what the script is for:

| group | job | may it decide a claim? |
|---|---|---|
| `tools/verify/` | checks and oracles that exit non-zero on failure | yes, they are the evidence |
| `tools/probe/` | exploration: statistics, sweeps, calibration | no, they find leads |
| `tools/export/` | write GeoJSON / GeoPackage / OSM from decoded data | no |
| `tools/firmware/` | extract, disassemble and cross-reference firmware | feeds firmware evidence only together with a Ghidra check |
| `tools/common/` | helpers shared by the groups above | n/a |
| `legacy/superseded/` | kept for history, retired by a later finding | no |

| old path | new path |
|---|---|
| `scripts/routing/oracle_s2_coords.py` | `legacy/superseded/oracle_s2_coords.py` |
| `scripts/firmware/cf1_super.py` | `tools/common/superblock_layout.py` |
| `scripts/routing/export_routable.py` | `tools/export/export_routable.py` |
| `scripts/geo/extract_00_geometry.py` | `tools/export/extract_road_geometry.py` |
| `scripts/geo/optimize_coords.py` | `tools/probe/calibrate_coords.py` |
| `scripts/codec_cf1/decode_try.py` | `tools/probe/decode_one_block.py` |
| `scripts/codec_cf1/sweep_decode.py` | `tools/probe/decode_sweep.py` |
| `scripts/geo/extract_anchors.py` | `tools/probe/extract_anchors.py` |
| `scripts/routing/find_parcel.py` | `tools/probe/find_parcel.py` |
| `scripts/codec_cf1/layout_probe.py` | `tools/probe/layout_probe.py` |
| `scripts/routing/oracle_find_parcel.py` | `tools/probe/oracle_find_parcel.py` |
| `scripts/geo/oracle_00_geometry.py` | `tools/probe/oracle_type00_geometry.py` |
| `scripts/codec_cf1/pass18_baseline.py` | `tools/probe/s4_flag18_stats.py` |
| `scripts/routing/check_carinet.py` | `tools/verify/check_carinet.py` |
| `scripts/routing/check_house_number_sides.py` | `tools/verify/check_house_number_sides.py` |
| `scripts/routing/check_04_house_numbers.py` | `tools/verify/check_house_numbers.py` |
| `scripts/geo/check_spatial_index.py` | `tools/verify/check_spatial_index.py` |
| `scripts/codec_cf1/check_tile00_relayout.py` | `tools/verify/check_tile00_relayout.py` |
| `scripts/routing/check_tmc_index.py` | `tools/verify/check_tmc_index.py` |
| `scripts/routing/check_tmc_locations.py` | `tools/verify/check_tmc_locations.py` |
| `scripts/routing/layer_stats.py` | `tools/verify/compare_scale_layers.py` |
| `scripts/routing/oracle_encode_0e.py` | `tools/verify/oracle_encode_type0e.py` |
| `scripts/routing/oracle_14_16.py` | `tools/verify/oracle_scale_layers.py` |
| `scripts/codec_cf1/oracle_00.py` | `tools/verify/oracle_type00.py` |
| `scripts/routing/oracle_0e.py` | `tools/verify/oracle_type0e.py` |
| `scripts/routing/oracle_0e_s0.py` | `tools/verify/oracle_type0e_s0.py` |
| `scripts/codec_cf1/validate.py` | `tools/verify/validate_decoder.py` |
