---
summary: Puts a destination signal arrow on a wire end, continuing the network of the source arrow with the same code.
related: AESOURCE, AEUPDATESIGREF, AEWIRENO
ribbon: Electrical tab › Insert Wires/Wire Numbers panel (Destination Arrow)
---

## Usage
1. Select the wire end for the destination arrow.
2. The **Signal - Destination Code** dialog opens. **Source codes (unmatched first)** lists the codes of the source arrows, those without a destination first; choosing one fills in the **Code** and the source's **Description**.
3. Click **OK**.

## Notes
- If the drawing has no source arrow yet, type the code the source will use. The command line notes when an arrow has no partner yet.
- Several destinations may use one source code.
- Corresponds to AutoCAD Electrical's `AEDESTINATION` (Destination Signal Arrow), within one drawing.
