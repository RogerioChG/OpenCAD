---
summary: Draws electrical wires as orthogonal runs that snap to component pins and other wires.
related: AEMULTIBUS, AEDOTTEE, AEWIRENO, AELADDER
ribbon: Electrical tab › Insert Wires/Wire Numbers panel
---

## Usage
1. Start wire at: pick the first point.
2. To point (Enter to finish): pick the next point. The run goes across first, then up or down, so it is drawn as one or two straight segments.
3. Keep picking points; each one continues from the last. Press Enter or Esc to finish.

## Notes
- A point near a component pin or a wire end snaps to it; otherwise a point on a wire snaps onto that wire. A small circle in the preview shows a connection.
- Wires are lines on the first wire layer of the drawing properties (`WIRES` by default). Each one gets an ID of its own.
- When the command ends, a dot is placed where three or more wires meet, as [`AEDOTTEE`](AEDOTTEE-Command) does, in the same undo step as the wires.
- Wires that only cross each other are not connected. Crossing gaps and loops are not drawn.
- Corresponds to AutoCAD Electrical's `AEWIRE`. Its prompt options (wire type, show connections, forced direction, continue) and angled wires are not available.
