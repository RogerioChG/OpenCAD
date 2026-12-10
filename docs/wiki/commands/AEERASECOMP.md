---
summary: Erases electrical components and joins the wire each one had broken.
related: AECOMPONENT, AEEDITCOMPONENT, AEXREF, ERASE
ribbon: Electrical tab › Edit Components panel (Delete Component)
---

## Usage
1. Select components to erase. The prompt counts the components picked so far.
2. Press Enter to erase them. Enter with nothing picked ends the command.

If components are selected before the command starts, they are erased at once.

## Notes
- When the two pieces of wire at a component's connection points line up, they are joined back into one wire, which keeps the first piece's ID.
- The cross-references of the remaining components are updated.
- One [`UNDO`](UNDO-Command) restores the components and the wire pieces.
- Corresponds to AutoCAD Electrical's `AEERASECOMP`. It does not offer to erase the related children or panel footprints.
