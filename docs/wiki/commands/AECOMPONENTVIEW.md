---
summary: Opens the Electrical Components pallet: the drawing's components as a tree by installation and location or by family, with a filtered list.
related: AECOMPONENT, AEEDITCOMPONENT, AEPROPERTIES
ribbon: Electrical tab › Project panel
---

## Usage
`AECOMPONENTVIEW` opens the **Electrical Components** pallet, docked on the right the first time; after that it opens where it was left. Close it with the pallet's close button. It can be docked, floated, collapsed and moved to a window of its own like any other pallet.

| Part | What it does |
|---|---|
| **Filter components** | Keeps the components whose tag, description, symbol, family, installation, location, manufacturer or catalog contains the text. |
| **By Location** / **By Family** | The tree groups the components by installation, then location, or by family code. Components without a code are listed under **(unassigned)**. |
| Tree | **All Components** lists every component; a branch lists its own. The number beside each branch counts the components that pass the filter. |
| List | Tag, description and symbol of the components of the chosen branch. Click a row to choose it; double-click it to zoom to it. |
| Right-click a row | **Zoom to** zooms to the component and selects it; **Edit Component** opens the [`AEEDITCOMPONENT`](AEEDITCOMPONENT-Command) dialog for it. |

## Notes
- The pallet always shows the current drawing. Its filter, grouping, folded branches and chosen component belong to each drawing: switching drawings shows that drawing's, and they go away when the drawing is closed.
- An action on a row runs on the drawing the row belongs to, which comes forward first. A row of a drawing that has closed, or of a component that has since been erased, does nothing.
- The list follows the drawing: commands, edits, `UNDO` and `REDO` that touch electrical objects update it.
- **Edit Component** is refused while another command is running; finish or cancel it first.
- AutoCAD Electrical shows the components of a project in the **Project Manager** (`AEPROJECT`) on its **Location View** tab (switched on by the `AELOCATIONVIEW` system variable). OpenCAD Studio works on one drawing at a time for now, so this pallet lists the current drawing's components; it has its own command because `AEPROJECT` is kept for the Project Manager of multi-sheet projects.
