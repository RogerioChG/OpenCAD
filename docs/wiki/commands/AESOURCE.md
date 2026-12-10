---
summary: Puts a source signal arrow on a wire end, so its network continues at the destination arrows with the same code.
related: AEDESTINATION, AEUPDATESIGREF, AEWIRENO
ribbon: Electrical tab › Insert Wires/Wire Numbers panel (Source Arrow)
---

## Usage
1. Select the wire end for the source arrow. The arrow is previewed on the nearest wire end.
2. The **Signal - Source Code** dialog opens with the next free code (`SIG1`, `SIG2`, ...). Change the **Code** if you like and add a **Description**.
3. Click **OK**. The arrow is inserted and selected.

## Notes
- The drawing needs a wire other than a ladder rail.
- A code has at most 32 characters, and only one source arrow may use it.
- The source and its destinations make one wire network: one wire number covers them. Each arrow shows where its partners are (`XREF`) and the wire number it carries (`WIRENO`).
- The arrow is a block reference on the `SYMS` layer with the code in `SIGCODE` and the description in `DESC1`.
- Corresponds to AutoCAD Electrical's `AESOURCE` (Source Signal Arrow), within one drawing.
