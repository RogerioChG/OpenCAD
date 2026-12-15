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
| USER1–USER20 | Free values. Rename columns in Project Properties under User fields. |
| Wire numbering | Whether networks of only this type get wire numbers |

- **Add wire type**: pick a color and a size (0,5 to 35 mm²) under *New wire type*, set *Wire numbering*, and click it.
- **Remove wire type**: select a row first. The default type and types with wires in the drawing cannot be removed; change those wires with [`AECONVERTWIRETYPE`](AECONVERTWIRETYPE-Command) first.
- **Mark as default**: select a row and click it.

Nothing is saved until **OK**; the new layers are then created, each in its conductor's color, and the types are stored in the drawing's `WD_M` block (`WIRELAYS` and `OCS_WIRETYPES`), in one undo step.

## Notes
- **Layer name format** expands `%C` (color), `%S` (size with the decimal separator replaced by an underscore and the MM2 suffix) and `%1` through `%5` (first five user fields). Use `%%` for a percent sign. New layer names cannot contain whitespace or reserved layer characters.
- Choose **Load selected type**, edit the fields and click **Update selected type** to change a definition without renaming its layer. Use `AESYNCWIRETYPE` to share selected layers.
- Drawings without wire types keep `WIRES` as their wire layer, with no color or size.
- A network gets no wire number only when **all** its wires are on types with *Wire numbering* off.
- Import from another drawing and *Make All Lines Valid Wires* are unavailable.
