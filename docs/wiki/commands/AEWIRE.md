---
summary: Draws electrical wires as orthogonal runs that snap to component pins and other wires.
related: AEMULTIBUS, AEDOTTEE, AEWIRENO, AELADDER
ribbon: Electrical tab › Insert Wires/Wire Numbers panel
---

## Usage
1. Start wire at or [Type]: pick the first point.
2. To point (Enter to finish) or [Type]: pick the next point. The run is drawn as one or two straight segments, and its first leg follows the cursor: moving across first draws across, then up or down; moving up or down first draws up or down, then across. Bring the cursor back near the last point to choose again.
- **Type** (`T`): choose the wire type for the wires that follow, by its button, layer name or number in the list.
3. Keep picking points; each one continues from the last. Press Enter or Esc to finish.

## Notes
- A point near a component pin or a wire end snaps to it; otherwise a point on a wire snaps onto that wire. A small circle in the preview shows a connection.
- Wires are lines on a wire layer. A wire that starts or ends on an existing wire takes that wire's type (layer), except a ladder rail; otherwise it uses the type chosen with `T` or the default type of [`AEWIRETYPE`](AEWIRETYPE-Command) (`WIRES` by default). Each line gets an ID of its own.
- When the command ends, a dot is placed where three or more wires meet, as [`AEDOTTEE`](AEDOTTEE-Command) does, in the same undo step as the wires.
- Wires that only cross each other are not connected. Crossing gaps and loops are not drawn.
- Corresponds to AutoCAD Electrical's `AEWIRE`. Its other prompt options (show connections, forced direction with V/H, continue) and angled wires are not available.
