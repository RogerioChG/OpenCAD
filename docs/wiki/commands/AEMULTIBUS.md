---
summary: Draws several parallel wires at once, such as a three-phase bus.
related: AEWIRE, AEDOTTEE, AELADDER
ribbon: Electrical tab › Insert Wires/Wire Numbers panel (Multiple Bus)
---

## Usage
1. The **Multiple Wire Bus** dialog opens. Enter the **Number of wires** (3 by default, at most 64) and the **Spacing** between them (half the rung spacing by default). Click **OK**.
2. Start of the bus (first wire): pick where the first wire starts.
3. To point (Enter to finish): pick each corner. The wires run in parallel and turn together.
4. Press Enter or Esc to finish.

## Notes
- The wires are lines on the first wire layer of the drawing properties, each with an ID of its own.
- When the command ends, dots are placed on the tees, in the same undo step as the wires.
- Corresponds to AutoCAD Electrical's `AEMULTIBUS` (Multiple Wire Bus). Starting from component pins or existing wires and flipping the phase order at a turn are not available.
