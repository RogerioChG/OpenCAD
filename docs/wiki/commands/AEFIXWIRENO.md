---
summary: Fixes a wire number so renumbering keeps it, or releases a fixed one.
related: AEWIRENO, AEEDITWIRENO, AEERASEWIRENUM
ribbon: Electrical tab › Edit Wires/Wire Numbers panel (Fix Wire Numbers)
---

## Usage
1. Select a wire number to fix or release.
2. A free number becomes fixed and a fixed one is released; the command line says which.

## Notes
- A fixed number sits on the `WIREFIXED` layer. Renumbering with [`AEWIRENO`](AEWIRENO-Command) and inserting a component on the wire leave it in place.
- Corresponds to AutoCAD Electrical's `AEFIXWIRENO`, one number at a time.
