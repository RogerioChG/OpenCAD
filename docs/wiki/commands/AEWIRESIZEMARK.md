---
summary: Marks the wire size on the wire with an oblique stroke and the value beside it, such as 1,5 mm² (IEC 60617).
related: AEWIRETYPE, AECONVERTWIRETYPE, AEWIRECOLORLABEL
ribbon: Electrical tab › Edit Wires/Wire Numbers panel (Wire Size Mark)
---

## Usage
1. Select the wire to mark (Enter to finish): pick a point on a wire. The point snaps onto the wire.
2. A short oblique stroke (`/`, at 45°) crosses the wire there, with the size of the wire's type beside its upper end.
3. Repeat for more marks; press Enter or Esc to finish.

## Notes
- The value is the size of the wire type ([`AEWIRETYPE`](AEWIRETYPE-Command)), always with one decimal place, using the interface language's decimal separator: `1,0 mm²` in Portuguese, `1.0 mm²` in English. A wire whose type has no size cannot be marked.
- The mark is a line and a text on the `WIRELABEL` layer, each with its own ID. It follows the wire under the stroke: [`AECONVERTWIRETYPE`](AECONVERTWIRETYPE-Command) rewrites it when that wire changes type.
- This is the IEC 60617 notation for conductor annotation. AutoCAD Electrical has no equivalent command; [`AEWIRECOLORLABEL`](AEWIRECOLORLABEL-Command) is its leadered label.
- Marks are not moved with the wire, and existing marks are not rewritten when the interface language changes.
