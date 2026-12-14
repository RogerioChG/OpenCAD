---
summary: Changes the selected wires to another wire type, moving them to its layer and updating their color/gauge labels.
related: AEWIRETYPE, AEWIRE, AEWIRECOLORLABEL
ribbon: Electrical tab › Edit Wires/Wire Numbers panel (Change/Convert Wire Type)
---

## Usage
1. In the **Change/Convert Wire Type** dialog, choose the wire type in *Change wires to* and click **Select wires**.
2. Select wires to change: pick each wire. Wires selected before the command are changed at once.
3. Press Enter. The wires move to the type's layer in one undo step, and every [`AEWIRECOLORLABEL`](AEWIRECOLORLABEL-Command) label pointing at them is rewritten.

## Notes
- Only lines on wire layers count as wires; other objects picked are ignored.
- Corresponds to AutoCAD Electrical's `AECONVERTWIRETYPE` (Change/Convert Wire Type). Converting plain lines into wires is not available.
