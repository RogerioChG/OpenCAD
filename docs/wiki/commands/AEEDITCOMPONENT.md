---
summary: Edits the tag, descriptions, catalog data, location and pin numbers of an electrical component.
related: AECOMPONENT, AEFIXTAG, AERETAG, AETOGGLENONC, AEERASECOMP
ribbon: Electrical tab › Edit Components panel
---

## Usage
1. Select component. If exactly one component is selected before the command starts, it is taken at once.
2. The **Edit Component** dialog opens with the component's values: tag (or terminal number and strip), description lines 1 to 3, manufacturer, catalog, rating, installation, location and pin numbers. A child offers the **Parent** list.
3. Click **OK**. The attributes are written and the cross-references updated.

## Notes
- A fixed tag (see [`AEFIXTAG`](AEFIXTAG-Command)) stays fixed when it is edited.
- Picking something that is not an electrical component says so and ends the command.
- Corresponds to AutoCAD Electrical's `AEEDITCOMPONENT`. Editing PLC modules, wire numbers and signal arrows from this command is not available; wire numbers have [`AEEDITWIRENO`](AEEDITWIRENO-Command).
