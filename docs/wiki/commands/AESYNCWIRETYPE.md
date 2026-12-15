---
summary: Synchronizes wire types through signal arrows and copies selected wire layers to project drawings.
related: AEWIRETYPE, AECONVERTWIRETYPE, AEWIRECOLORLABEL, AELIVEUPDATE
---

## Usage

Select **Apply the source wire type to signal destinations** to follow each signal code from its source to all matching destinations. The physical wires on the destination network take the type of the wire at the source arrow. Resolve duplicate sources before synchronizing.

Select one or more layer names to create or overwrite the corresponding layers in the other drawings of the active project. The operation copies the conductor color, size, numbering flag, user values, layer color, linetype and lineweight. The default layer of each destination is preserved. Leave all layers unselected to synchronize only the signal networks.

Open drawings receive editable changes. Closed drawings appear in the project task list. Open the destination and save the project to complete the update.
