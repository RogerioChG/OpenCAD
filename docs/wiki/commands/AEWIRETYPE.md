---
summary: Creates and edits the drawing's wire types: wire layers with the conductor color, the size in mm² and wire numbering on or off.
related: AEWIRE, AECONVERTWIRETYPE, AEWIRECOLORLABEL, AEWIRENO
ribbon: Electrical tab › Insert Wires/Wire Numbers panel (Create/Edit Wire Type)
---

## Usage
`AEWIRETYPE` opens the **Create/Edit Wire Type** dialog with a grid of the drawing's wire types:

| Column | Meaning |
|---|---|
| Default | `*` on the default type, used by new wires that do not join another wire |
| Used | `x` when the drawing has wires on that layer |
| Wire color | Conductor color (`PRETO`, `AZUL-CLARO`, ...) |
| Wire size | Cross-section in mm² (`1,5 mm²`) |
| Layer name | The wire layer, named `%C_%S` (`PRETO_1_5MM2`) |
| Wire numbering | Whether networks of only this type get wire numbers |

- **Add wire type**: pick a color and a size (0,5 to 35 mm²) under *New wire type*, set *Wire numbering*, and click it.
- **Remove wire type**: select a row first. The default type and types with wires in the drawing cannot be removed; change those wires with [`AECONVERTWIRETYPE`](AECONVERTWIRETYPE-Command) first.
- **Mark as default**: select a row and click it.

Nothing is saved until **OK**; the new layers are then created, each in its conductor's color, and the types are stored in the drawing's `WD_M` block (`WIRELAYS` and `OCS_WIRETYPES`), in one undo step.

## Notes
- A wire type is a wire layer, as in AutoCAD Electrical. The layer name uses only letters, digits, `-` and `_`, which DWG R14 also accepts: the decimal separator of the size becomes `_`.
- Drawings without wire types keep `WIRES` as their wire layer, with no color or size.
- A network gets no wire number only when **all** its wires are on types with *Wire numbering* off.
- Corresponds to AutoCAD Electrical's `AEWIRETYPE`. The User1–User20 columns, the layer name format, import from another drawing and *Make All Lines Valid Wires* are not available.
