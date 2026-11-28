# OpenCarin Examples

This directory contains practical examples and scripts that demonstrate how to use the reverse-engineered `carin-compiler` components to extract and process data from the CARINdb ISO.

## Available Examples

### `01_extract_country_network` (retired)
Moved to `legacy/superseded/example_01_extract_country_network/`: it assumed `0x0E` is the road graph and that S2 holds coordinates, both disproved. Use `05_routable_export` instead.

### `03_address_lookup`
Looks up a street address (country, city, street, number) through the disc's own search structures (`0x0A` → `0x0D` → `0x0C` → `0x0F` → `0x0E` → `0x00` / `0x04`) and prints its position, with an OpenStreetMap link to check it.

### `04_update_modugno_roundabout`
Updates a piece of the map from OpenStreetMap on a copy of the disc: a roundabout built at Modugno after the 2016 data replaces the old crossing in a street-level tile and its coarse tile, with every reference into them rewritten (delta against OSM, tile editor, validation, read back with the Python and the Rust decoder). Every change is logged in `CHANGES.md`; not run on a unit (`HARDWARE_TEST.md`).

### `05_routable_export`
Exports the street-level road graph of a bounding box (nodes, segments with one-ways, speeds, names, forbidden turns) to GeoPackage, CSV and OSM XML, builds an OSRM graph from it and routes on it. Region-based; the README lists what is and is not exported and how travel times are modelled.

### `06_osm_vs_disc_modugno`
A read-only data study: compares both DVDs (21708, 21734) with OpenStreetMap, field by field, to say which unexplained fields of the street-tile segment record are explained, which are hints and what is unknown (`+0x1D` bit 0 = has house numbers, form of way 7, `+0x10` bit 7, speed category, node flags, S10 flags 2/3, signposts). Nothing is written to a disc; `dataset/` is small, ignored and regenerable. Verdicts per field in `CHANGES.md`; not run on a unit.

### `07_firmware_emulator`
Runs a function of the RoadRunner firmware (the `dbq` descriptor builder) on the Mac with a MIPS emulator, on real tiles of both DVDs, to test the firmware readings by execution. The output matches the documented field map on 758 / 1,164 segments, and flipping every input bit gives the exact map of which S4 bit decides which descriptor byte (and which bits the guidance never sees). `dbpa_tmc.py` runs the `dbpa` TMC row matcher on a synthetic two-link parcel (48 cases, see `docs/fw/05-rr-dbpa-tmc.md`). Read-only, nothing is written to a disc or run on a unit.

## Setup
Before running the examples, ensure your environment is fully set up:
```bash
# Sync dependencies (including shapely for geospatial operations)
uv sync

# Ensure the spatial parcel index has been built (requires the ISO)
python tools/probe/find_parcel.py
```
