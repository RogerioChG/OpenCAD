---
summary: Sets the Electrical properties of the drawing: sheet values, ladder defaults, tag and wire number formats.
related: AELADDER, AECOMPONENT, AEWIRENO, AERETAG, AEXREF
ribbon: Electrical tab › Project panel
---

## Usage
Without an associated active project, `AEPROPERTIES` opens the **Drawing Properties** dialog with the drawing's current values. Click **OK** to save them. For an associated project sheet, see the opt-in F1 route below.

| Group | Field | What it sets |
|---|---|---|
| Drawing | **Sheet**, **Drawing** | The sheet value (`%S` in formats) and the drawing number (`%D`). |
| | **Installation**, **Location** | The default installation and location codes (`%I`, `%L`) offered to new components. |
| | **Standard** | `IEC` or `JIC`. It decides the family code a new component is tagged with (a relay coil is `K` under IEC, `CR` under JIC). |
| | **Sistema de referência** | Escada, grade XY ou zonas X. Configure a geometria com `AEXYGRID` ou `AEXZONE`. |
| | **Tag IEC combinada** | Identifica os componentes por `=INST+LOC-TAG`. Use `AEUPDATEIECTAG` para atualizar as tags da folha. |
| Ladder defaults | **Rung spacing**, **Width**, **Rungs**, **First reference**, **Reference increment**, **Draw rungs** | The values [`AELADDER`](AELADDER-Command) proposes. |
| Component tags | **Tag mode** | **Line reference** (the tag carries the ladder reference of the component, `K105`) or **Sequential** (`K1`, `K2`, ...). |
| | **Format** | The tag format: `%F` family, `%N` number, `%S` sheet, `%D` drawing, `%I` installation, `%L` location. It must contain `%N`. |
| | **Suffixes** | Comma-separated suffixes added when a line-reference tag is taken (`K105A`, `K105B`, ...). |
| | **Cross-reference format** | How cross-references are written: `%N` the line reference, `%S` the sheet. |
| | **Symbol scale**, **Text height** | The scale of inserted symbols and the height of the text the Electrical commands write. |
| Wire numbers | **Mode**, **Format**, **Start**, **Increment**, **Suffixes** | How [`AEWIRENO`](AEWIRENO-Command) numbers wires: by line reference or sequentially from **Start** in steps of **Increment**. The format must contain `%N`. |
| | **Placement** | **Above**, **In line** or **Below** the wire. |
| | **Wire layers** | Comma-separated layers whose lines are wires. [`AEWIRE`](AEWIRE-Command) and [`AEMULTIBUS`](AEMULTIBUS-Command) draw on the first one. |

## Notes
- The settings are stored in the drawing, as attributes of a `WD_M` block reference, and travel with the DWG or DXF file. A drawing without one uses the defaults (IEC, line-reference tags `%F%N`, 12 rungs of 20 units starting at 100).
- A value that does not fit (a format without `%N`, a negative number) cancels the dialog with a message naming the field.
- Saving also creates the Electrical layers (`WIRES`, `LADDER`, `LINEREF`, `SYMS`, `TAGS`, `DESC`, `XREF`, `TERMS`, `MISC`, `WIRENO`, `WIREFIXED`, `REPORTS`) that the drawing lacks.
- The single-drawing route edits that drawing's `WD_M`. Project settings and sheet overrides use the separate opt-in F1 route below.
- The single-drawing route corresponds to AutoCAD Electrical's `AEPROPERTIES` (Drawing Properties), without its tabs and without inheritance from project settings.

## Projeto multifolha (em desenvolvimento)

Com a feature opt-in `electrical-project`, se a aba atual corresponde a uma folha da sessão de projeto ativa, `AEPROPERTIES` seleciona essa folha e abre [AESHEETPROPERTIES](AESHEETPROPERTIES-Command), com propriedades herdadas e substituições no manifesto. Sem essa associação, conserva o diálogo de `WD_M` descrito acima. Use [AEPROJECTPROPERTIES](AEPROJECTPROPERTIES-Command) para os padrões do projeto. Campo de substituição vazio usa o padrão do projeto; não comprova propagação automática aos desenhos existentes. Herança, validação de campos e gravação ainda exigem testes integrados F1; a rota não libera AppImage.
