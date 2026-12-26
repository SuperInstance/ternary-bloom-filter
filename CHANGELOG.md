## 0.2.1

- Licence: MIT, everywhere and only MIT.
- Visitor-facing README: install, latest release, version history.

# Changelog

## 0.2.0

Positions and packed words differ from 0.1.0: filters cannot be mixed between the two.

- Blocking one item no longer erases another. Slots were overwritten, and the hash gave `"Aa"` and `"BB"` identical positions.
- The positions for one item are spread independently; they were a fixed offset apart. With 50 items and 3 hashes, 0.1.0 wrongly reported 36% of absent items; now 0.26%.
- A block now wins over an allow, in either order of insertion.
- `merge` is a symmetric union and adds the counts.
- `pack_for_gpu` uses `10` for a slot marked both ways.
- `new(0)` uses one hash.
