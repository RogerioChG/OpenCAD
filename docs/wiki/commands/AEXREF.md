---
summary: Updates the cross-references between parent components and their contacts.
related: AECOMPONENT, AERETAG, AEPROPERTIES, AEUPDATESIGREF
ribbon: Electrical tab › Edit Components panel (Cross-Reference)
---

## Usage
`AEXREF` asks nothing. It rewrites the cross-reference attributes of every component and reports how many changed.

## Notes
- A parent lists where its normally open contacts are in `XREFNO` and its normally closed ones in `XREFNC`; a contact shows where its parent is in `XREF`. Parent and contacts are related by equal tags.
- A location is written with the cross-reference format of the drawing properties (`%N` the ladder reference, `%S` the sheet); `?` means the component is not on a ladder.
- Inserting, editing, erasing, retagging and toggling components update the cross-references by themselves; `AEXREF` is for a drawing edited with other commands.
- Without an active project, corresponds to AutoCAD Electrical's `AEXREF` (Component Cross-Reference) on one drawing, as text. Graphical and table cross-references remain outside this route.

## Projeto multifolha (em desenvolvimento)

Com a feature opt-in `electrical-project` e uma sessão de projeto ativa, `AEXREF` solicita a atualização de referências do projeto, incluindo componentes e setas entre folhas, sem renumerar tags ou fios. Sem sessão de projeto, conserva a rota do desenho da aba. Não há argumento adicional para escolher o escopo. Projeto ocupado, somente leitura ou fontes em conflito podem impedir a operação; associação por tag, gravação e recuperação multifolha ainda exigem aceite F1 próprio. [AEPROJUPDATE](AEPROJUPDATE-Command) oferece as opções de atualização do projeto. A rota implementada não representa validação integrada ou liberação de AppImage.
