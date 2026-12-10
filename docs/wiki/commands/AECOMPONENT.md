---
summary: Inserts a schematic component from the icon menu, breaking the wire it is dropped on and tagging it.
related: AERELAYMENU, AEPUSHBUTTONSMENU, AESELECTORSWITCHMENU, AELIMITSWITCHMENU, AEPILOTLIGHTSMENU, AETERMINALMENU, AEEDITCOMPONENT, AEERASECOMP
ribbon: Electrical tab › Insert Components panel (Icon Menu)
---

## Usage
1. The **Insert Component** icon menu opens. The buttons along the top choose a category; the tiles below show its symbols.
2. Choose **Horizontal** or **Vertical**, then click a symbol tile. **Close** without choosing a tile ends the command.
3. Specify the insertion point. A preview follows the cursor. Near a wire the symbol jumps onto it and turns to the wire's direction.
4. The **Insert Component** dialog opens. Fill it in and click **OK**.

## The Insert Component dialog
| Field | What it holds |
|---|---|
| **Tag** | The component tag, proposed from the drawing properties. A child (a contact) offers a **Parent** list with the tags of the parents of its family; picking one fills in the tag. |
| **Terminal number**, **Terminal strip** | Shown for a terminal instead of the tag and the pins. |
| **Description** | Lines 1 to 3 (`DESC1`–`DESC3`). |
| **Catalog data** | **Manufacturer**, **Catalog** and **Rating** (`MFG`, `CAT`, `RATING1`). |
| **Installation / Location** | Proposed from the drawing properties (`INST`, `LOC`). |
| **Pins** | **Pin 1** and **Pin 2**: 13/14 for a normally open contact, 11/12 for a normally closed one, A1/A2 for a relay or timer coil. |

## Symbol library
| Category | Symbols (block name) |
|---|---|
| Push Buttons | Push Button NO (`HPB11`), Push Button NC (`HPB12`), Push Button NO child (`HPB21`), Push Button NC child (`HPB22`), Emergency Stop NC (`HPB12E`) |
| Selector Switches | Selector Switch NO (`HSS11`), NC (`HSS12`), NO child (`HSS21`), NC child (`HSS22`) |
| Limit Switches | Limit Switch NO (`HLS11`), NC (`HLS12`) |
| Relays/Contacts | Relay Coil (`HCR1`), Relay Contact NO (`HCR21`), NC (`HCR22`) |
| Timers | Timer Coil, on delay (`HTD1`), Timer Contact NO, timed close (`HTD21`), NC, timed open (`HTD22`) |
| Motor Control | Motor Starter Coil (`HMS1`), Motor Starter Contact NO (`HMS21`), NC (`HMS22`), Overload Heater (`HOL1`), Overload Contact NC (`HOL22`), Motor (`HMO1`) |
| Pilot Lights | Pilot Light (`HLT1`) |
| Fuses/Circuit Breakers | Fuse (`HFU1`), Circuit Breaker (`HCB1`) |
| Terminals/Connectors | Terminal, round (`HT0001`), Terminal, square (`HT0002`) |
| Miscellaneous | Horn / Buzzer (`HAN1`), Resistor (`HRE1`), Generic Device (`HDV1`) |

A vertical symbol has the same name with `V` in place of the leading `H` (`VCR1`).

## Notes
- The wire under the symbol is cut between the symbol's two connection points, and a wire number that is not fixed and would sit under the symbol is removed. The first piece of the cut wire keeps the wire's ID.
- In line-reference tag mode a parent is tagged with its family code and the ladder reference it sits on (`K105`, then `K105A`, `K105B` when taken); off a ladder, and in sequential mode, it takes the lowest free number (`K1`). Terminals get no tag.
- The component is inserted on the `SYMS` layer as a block reference with attributes; the cross-references of the drawing are brought up to date.
- One [`UNDO`](UNDO-Command) removes the component and restores the wire.
- Corresponds to AutoCAD Electrical's `AECOMPONENT` (Icon Menu); the block and attribute names follow its conventions. Catalog lookup, the multiple-insert options and user icon menus are not available.
