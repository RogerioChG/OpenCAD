---
summary: Applies pending electrical updates to the drawing.
related: AEPROPERTIES, AESHEETPROPERTIES, AEPROJECTPROPERTIES, AESYNCWIRETYPE
---

## Usage

Set **Live updates** in Drawing Properties. Project drawings can inherit the project setting. Online updates numbers, references, signal arrows and tee dots with each CAD edit. Undo restores the associated changes with the edit. Offline defers changes until this command runs. Off disables the command and automatic updates. Wire numbering starts with AEWIRENO: on a drawing without any wire number, neither edits nor this command number the networks.

Run this command before closing an offline drawing. Opening a queued project drawing refreshes its references using the latest sources. Save the project to complete the task.
