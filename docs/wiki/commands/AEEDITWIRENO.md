---
summary: Edits the text of a wire number and whether it is fixed.
related: AEWIRENO, AEFIXWIRENO, AEERASEWIRENUM
ribbon: Electrical tab › Edit Wires/Wire Numbers panel (Edit Wire Number)
---

## Usage
1. Select wire number.
2. The **Edit Wire Number** dialog shows the **Wire number** and the **Fixed** box. Change them and click **OK**.

## Notes
- A fixed number is moved to the `WIREFIXED` layer, a free one to `WIRENO`. [`AEWIRENO`](AEWIRENO-Command) never changes a fixed number.
- Corresponds to AutoCAD Electrical's `AEEDITWIRENO`. Placing a number on a wire that has none is done with [`AEWIRENO`](AEWIRENO-Command).
