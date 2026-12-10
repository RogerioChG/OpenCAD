---
summary: Fixes a parent component's tag so retagging keeps it, or releases a fixed one.
related: AERETAG, AEEDITCOMPONENT
ribbon: Electrical tab › Edit Components panel (Fix/UnFix Tag)
---

## Usage
1. Select a component to fix or release its tag.
2. A free tag becomes fixed and a fixed tag is released. The command line says which.

## Notes
- The tag attribute is renamed `TAG1F` while it is fixed and back to `TAG1` when released, as in AutoCAD Electrical drawings.
- Only a parent's tag can be fixed: a contact follows its parent.
- [`AERETAG`](AERETAG-Command) leaves fixed tags alone.
- Corresponds to AutoCAD Electrical's `AEFIXTAG`. The fixed tag is not moved to another layer.
