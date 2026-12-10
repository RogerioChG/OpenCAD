---
summary: Swaps a contact between normally open and normally closed, keeping its tag and attribute values.
related: AECOMPONENT, AEEDITCOMPONENT, AEXREF
ribbon: Electrical tab › Edit Components panel (Toggle NO/NC)
---

## Usage
1. Select a contact to toggle NO/NC.
2. The contact's block is replaced by the opposite one of the same family (`HCR21` becomes `HCR22`), at the same place and scale. The command line says which way it changed.

## Notes
- The attribute values, the object's handle and its ID are kept, and the parent's cross-reference is updated (`XREFNO`/`XREFNC`).
- Only library contacts can be toggled. A coil, or a symbol without an opposite contact, is refused with a message.
- Corresponds to AutoCAD Electrical's `AETOGGLENONC`.
