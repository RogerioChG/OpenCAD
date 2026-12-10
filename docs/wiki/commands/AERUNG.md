---
summary: Draws a rung between the rails of a ladder at the reference you pick.
related: AELADDER, AEWIRE
ribbon: Electrical tab › Edit Wires/Wire Numbers panel (Add Rung)
---

## Usage
1. Pick the rung position inside a ladder. The preview shows the rung at the nearest reference.
2. The rung is drawn from rail to rail and the command line names its reference.

## Notes
- The drawing needs a ladder; without one, the command says to insert one with [`AELADDER`](AELADDER-Command).
- A rung already drawn at that reference is not drawn twice.
- The rung is a wire on the `WIRES` layer.
- Corresponds to AutoCAD Electrical's `AERUNG` (Add Rung).
