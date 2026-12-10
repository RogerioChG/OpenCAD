---
summary: Updates the references and wire numbers shown on the signal arrows of the drawing.
related: AESOURCE, AEDESTINATION, AEWIRENO
ribbon: Electrical tab › Insert Wires/Wire Numbers panel (Update Signal References)
---

## Usage
`AEUPDATESIGREF` asks nothing. Each arrow's `XREF` (where its partner arrows are) and `WIRENO` (the number of its network) are rewritten, and the command line reports how many arrows changed.

## Notes
- Inserting an arrow and [`AEWIRENO`](AEWIRENO-Command) update the arrows by themselves; run this after moving or editing them with other commands.
- Corresponds to AutoCAD Electrical's `AEUPDATESIGREF`, within one drawing.

## Projeto multifolha (em desenvolvimento)

Com a feature opt-in `electrical-project` e uma sessão de projeto ativa, `AEUPDATESIGREF` solicita a mesma atualização de referências de projeto usada por [AEXREF](AEXREF-Command), incluindo componentes e setas entre folhas, sem renumerar tags ou fios. Sem sessão de projeto, conserva a atualização das setas do desenho da aba. Não há argumento adicional de escopo. Projeto ocupado, somente leitura ou fontes em conflito podem impedir a operação. [AEPROJUPDATE](AEPROJUPDATE-Command) oferece as demais opções; sincronização, gravação e recuperação multifolha ainda exigem testes integrados F1. A descrição da rota não comprova execução ou liberação de AppImage.
