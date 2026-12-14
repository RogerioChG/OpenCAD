---
summary: Inserts leadered labels with the color and size of the wire they point to, such as PRETO 1,5 mm².
related: AEWIRETYPE, AECONVERTWIRETYPE, AEWIRE
ribbon: Electrical tab › Edit Wires/Wire Numbers panel (Wire Color/Gauge Labels)
---

## Usage
1. Select the wire to label (Enter to finish): pick a point on a wire. The point snaps onto the wire.
2. Label location: pick where the text goes. A leader with an arrow runs from the wire to the text.
3. Repeat for more labels; press Enter or Esc to finish.

## Notes
- The text is the wire type's color and size (`PRETO 1,5 mm²`), or the layer name for a wire layer without a type.
- The label is a line, an arrow and a text on the `WIRELABEL` layer, each with its own ID. It follows the wire under the arrow tip: [`AECONVERTWIRETYPE`](AECONVERTWIRETYPE-Command) rewrites it when that wire changes type.
- Corresponds to AutoCAD Electrical's `AEWIRECOLORLABEL` (Wire Color/Gauge Labels). Labels are not moved with the wire and in-line labels are not available.
