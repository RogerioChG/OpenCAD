---
summary: Opens the Insert Component icon menu on the Terminals/Connectors page.
related: AECOMPONENT, AEEDITCOMPONENT, AERELAYMENU, AEPUSHBUTTONSMENU, AESELECTORSWITCHMENU, AELIMITSWITCHMENU, AEPILOTLIGHTSMENU
ribbon: Electrical tab › Insert Components panel (Terminals)
---

## Usage
1. The **Insert Component** icon menu opens on the **Terminals/Connectors** category. The buttons along the top switch to another category.
2. Choose **Horizontal** or **Vertical**, then click a symbol tile.
3. Specify the insertion point and fill in the **Insert Component** dialog, as for [`AECOMPONENT`](AECOMPONENT-Command).

## Notes
- `AETERMINALMENU` is [`AECOMPONENT`](AECOMPONENT-Command) opened on the **Terminals/Connectors** page; everything after the menu is the same.
- A terminal asks for its **Terminal number** and **Terminal strip** instead of a tag. The wire number passes through a terminal: the wires on both sides are one network. [`AEAUDIT`](AEAUDIT-Command) reports a terminal number used twice on one strip.
- AutoCAD Electrical has no separate command for this page: its terminal symbols are picked from the icon menu of `AECOMPONENT`.
