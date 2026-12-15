---
summary: Inserts a ladder: the two rails, optional rungs and the line reference numbers.
related: AERUNG, AEPROPERTIES, AEWIRE, AECOMPONENT
ribbon: Electrical tab › Insert Wires/Wire Numbers panel (Insert Ladder)
---

## Usage
1. The **Insert Ladder** dialog opens with the defaults of the drawing properties: **Width**, **Spacing** (between rungs), **Rungs**, **First reference**, **Index** (the reference increment), **Phase** (1 or 3), **Draw rungs** and **Reference numbers**.
2. Click **OK**.
3. Start position of first rung: pick the top of the left rail. A preview of the ladder follows the cursor.

The command line reports the ladder's name and its references (`Ladder L1: references 100 to 111.`).

## Notes
- The first reference proposed follows the last ladder already in the drawing. If the references overlap another ladder's, the new ladder starts after them and the command line says so.
- A three-phase ladder draws three rails at rung spacing and no rungs.
- Rails and rungs are wires on the `WIRES` layer; the reference numbers are on `LINEREF`. The ladder keeps its settings, an ID and a short name (`L1`, `L2`, ...) in the drawing.
- The ladder references are what line-reference tags, wire numbers and cross-references are made from.
- Corresponds to AutoCAD Electrical's `AELADDER`. Use `AEREVISELADDER`, `AERENUMBERLADDER`, `AEXYGRID` or `AEXZONE` for other reference operations.
