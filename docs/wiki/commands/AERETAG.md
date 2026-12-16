---
summary: Retags every parent component of the drawing whose tag is not fixed, following the current tag settings.
related: AEFIXTAG, AEPROPERTIES, AEXREF, AEEDITCOMPONENT
ribbon: Electrical tab › Edit Components panel (Retag Components)
---

## Usage
`AERETAG` asks nothing. It works out each parent's tag again, in ladder-reference order and then left to right, and writes the ones that change. The command line reports how many components were retagged, or that every tag is already in order.

## Notes
- Fixed tags (see [`AEFIXTAG`](AEFIXTAG-Command)) and terminals keep theirs, and their tags are reserved first.
- In a project, a parent tag is unique across all its drawings, open or closed: when the line-reference tag is already used by a parent on another drawing, the next suffix of the tag suffix list (`TAG-RSUF`) is used (`K102A`, `K102B`…). The same rule applies when inserting a component and when ladder revisions or reference-mode changes retag. Outside a project, uniqueness is per drawing.
- The children (contacts) of a retagged parent take its new tag, on this drawing and on the other drawings of the project, and the cross-references are updated. A contact follows the parent it is linked to; the tag text decides only for a contact without that link.
- The whole drawing is retagged: there is no selection or project scope yet.
- Corresponds to AutoCAD Electrical's `AERETAG` (Retag Components) run on the active drawing.
