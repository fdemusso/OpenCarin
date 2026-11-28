# Superseded: do not use

This example (and the `decode_s2_coords` call in `export_geojson.py` / `export_gpkg.py`) rests on two
conclusions that the data disproved (see `docs/carindb/06-objectives-roadmap.md` section 3):

- `0x0E` is the **street-name directory**, not the routing graph; the graph is S4 of `0x00`-`0x03`.
- `0x0E` S2 `+8..+14` are even/odd house-number ranges, not coordinate deltas, and `find_parcel` does not
  index `0x0E` by S2 anchors.

The geometry these scripts write is therefore wrong. To extract a road network for a region use
`tools/export/export_routable.py` (example `05_routable_export`), which reads the street-level tiles.
Kept for history only.
