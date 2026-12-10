---
summary: Gives every electrical object of the drawing a stable ID of its own and renews IDs repeated by copies.
related: AECOMPONENT, AEWIRE, AELADDER
---

## Usage
`AEASSIGNIDS` asks nothing. It has no ribbon button: type it at the command line. The command line reports how many objects got an ID and how many copied IDs were renewed, or that every electrical object already has one.

## Notes
- Every object the Electrical commands make is born with an ID (a GUID kept in the object's extended data, so it survives saving and reopening DWG and DXF files). This command is for drawings made before IDs existed and for drawings from AutoCAD Electrical whose components, wire numbers, signal arrows and wires (lines on the wire layers) are recognized.
- A plain [`COPY`](COPY-Command) repeats the original's ID. The oldest object keeps it and the copies get new ones; the parts of a copied ladder share one new ID and get a free short name.
- Copies made with `COPY` are not given new IDs at the moment they are made yet; run `AEASSIGNIDS` after copying electrical objects.
- One [`UNDO`](UNDO-Command) takes all the changes back.
- AutoCAD Electrical has no equivalent command.
