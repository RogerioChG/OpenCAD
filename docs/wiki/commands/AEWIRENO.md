---
summary: Places wire numbers on the wire networks of the drawing, numbered by ladder reference or sequentially.
related: AEEDITWIRENO, AEFIXWIRENO, AEERASEWIRENUM, AEPROPERTIES, AEUPDATESIGREF
ribbon: Electrical tab › Insert Wires/Wire Numbers panel
---

## Usage
1. The **Sequential Wire Numbers** dialog opens.
2. Under **Wires**, choose **New wires only** or **All wires (renumber)**. Tick **Insert as fixed** to place the new numbers fixed.
3. Click **OK**. The command line reports how many numbers were placed.

## Notes
- A network is every wire connected together, end to end or at a tee, and continued through terminals and through signal arrows with matching codes. Each network that reaches a component pin gets one number; a network of ladder rails alone gets none.
- In line-reference mode a network is numbered after the lowest ladder reference it touches (`105`, then `105A` when taken); in sequential mode numbers run from **Start** in steps of **Increment**. Both follow the format and suffixes of [`AEPROPERTIES`](AEPROPERTIES-Command).
- **New wires only** leaves networks that already have a number alone. **All wires** first removes every number that is not fixed, then numbers every network again.
- A fixed number is never changed or removed by this command.
- The number is a `WD_WNH`/`WD_WNV` block reference on the middle of the network's longest horizontal wire (or its longest wire), on the `WIRENO` layer (`WIREFIXED` when fixed). Afterwards the signal arrows are updated to show the number they carry.
- Corresponds to AutoCAD Electrical's `AEWIRENO` (Wire Numbers) on the active drawing. Three-phase and PLC wire numbers are not available yet.
