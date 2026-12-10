---
summary: Retags every parent component of the drawing whose tag is not fixed, following the current tag settings.
related: AEFIXTAG, AEPROPERTIES, AEXREF, AEEDITCOMPONENT
ribbon: Electrical tab › Edit Components panel (Retag Components)
---

## Usage
`AERETAG` asks nothing. It works out each parent's tag again, in ladder-reference order and then left to right, and writes the ones that change. The command line reports how many components were retagged, or that every tag is already in order.

## Notes
- Fixed tags (see [`AEFIXTAG`](AEFIXTAG-Command)) and terminals keep theirs, and their tags are reserved first.
- The children (contacts) of a retagged parent take its new tag, and the cross-references are updated.
- The whole drawing is retagged: there is no selection or project scope yet.
- Corresponds to AutoCAD Electrical's `AERETAG` (Retag Components) run on the active drawing.
