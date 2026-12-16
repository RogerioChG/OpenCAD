---
summary: Checks the drawing's electrical data (tags, contacts, terminals, wires and wire numbers) and lists the problems found.
related: AESCHEMATICREPORT, AEMISSINGCATREPORT, AEDOTTEE, AEWIRENO
ribbon: Electrical tab › Reports panel (Electrical Audit)
---

## Usage
1. `AEAUDIT` checks the drawing and reports the number of issues on the command line.
2. The **Electrical Audit** dialog lists them, errors first, as severity, code and message.
3. Double-click an issue, or select it and click **Zoom to**, to select and zoom to the object. **Close** ends the command.

## Checks
| Code | Severity | Finds |
|---|---|---|
| `NO_TAG` | Error | A parent component without a tag. |
| `DUP_TAG` | Error | Two parent components with the same tag; in a project drawing, also a parent whose tag is used by a parent on another drawing of the project (run `AERETAG` to give it a suffix). |
| `DUP_TERMINAL` | Error | A terminal number used twice on one terminal strip. |
| `MIXED_WIRENO` | Error | One wire network carrying several fixed numbers. |
| `DUP_WIRENO` | Error | One fixed wire number on several networks. |
| `NO_PARENT` | Warning | A contact whose tag matches no parent. |
| `DANGLING_WIRE` | Warning | A wire end that connects to nothing. |
| `ZERO_WIRE` | Warning | A wire of zero length. |
| `NO_CHILD` | Info | A relay, timer or motor starter coil without contacts (in a project, on no drawing). |
| `OPEN_PIN` | Info | A component pin with no wire or other pin on it. |

## Notes
- The audit only reads the drawing; it changes nothing.
- Corresponds to AutoCAD Electrical's `AEAUDIT` (Electrical Audit) on the active drawing, with a smaller set of checks. The drawing audit (`AEAUDITDWG`) is not available.
