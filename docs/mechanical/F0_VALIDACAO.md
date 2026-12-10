# F0 — fundação mecânica validada

**F0 técnica concluída; MEC-001 validado no escopo abaixo em 09/12/2026.**
Base: `feature/electrical`, HEAD `05c350046a2d7cc4c7008f3814764430e078f48d`,
com alterações locais compartilhadas, sem commit desta entrega.
O aceite é de fundação técnica própria; F1, interface visual, conteúdo normativo
e compatibilidade semântica com outros produtos têm validações próprias.

## Entrega

- Identidade separada para definição, ocorrência e vista; vistas não multiplicam
  a quantidade física. BOM falível, numeração persistida e diagnóstico de corrupção.
- Estado autoritativo versionado em `OCS_MECHANICAL/STATE`, preservação de schema
  desconhecido, recusa de sobrescrita inválida e markers por entidade.
- Operações por documento com staging e replay do recorder/estrutura reais.
- [Cópia semântica explícita](../../crates/ocs_session/src/mechanical/copy.rs)
  com remapeamento de IDs, handles, vistas, TABLE e componentes tipados dos balões.
- [Fixtures autorais reproduzíveis](fixtures/f0/README.md), matriz por versão,
  [decisões arquiteturais](F0_DECISOES.md) e [benchmark inicial](F0_BENCHMARK.md).

## Provas executadas

| Frente | Resultado | Brasília | Evidência |
| --- | --- | --- | --- |
| Histórico e cópia, incluindo cadeia composta | **27/27**, sem falhas ou ignorados | 17:50:43–17:50:48 | `history-copy-composed.log` e `history-copy-composed-execution.json` |
| Persistência pelo codec e sessão | **19/19**, sem filtros ou ignorados | 18:03:43–18:03:57 | `io-capabilities/combined-frozen.log` e JSON homônimo |
| Consumidor real `ocs_io` | **3/3**, sem filtros ou ignorados | mesma execução sequencial | mesmos log/metadados |

A prova composta executou **cópia → undo → redo → DWG → DXF → DWG → DXF**
no mesmo documento AC1032. Um undo restaurou o Document anterior completo;
um redo restaurou a cópia completa. As quatro reaberturas preservaram modelo,
payload STATE, IDs, mapa de 6 pares/12 handles, quantidade 2, duas vistas,
duas TABLEs e dois balões. Inventário XRecord 340/341, Circle, Leader e
`Leader.annotation_handle` continuaram associados às suas entidades.
Caches raw foram limpos antes de escrever; nenhum diagnóstico de perda do codec.

A matriz I/O usa outra fixture: placa ×1, pinos ×2, uma vista adicional,
TABLE 3×7 e balão TEXT/CIRCLE/LEADER. Verifica duas gravações/reaberturas por
formato/versão, com igualdade semântica, handles, proprietários, payload exato,
XDATA, estilo efetivo e apresentação TABLE. Intercâmbio AC1032 adicional passou
por quatro reaberturas. Schema futuro e JSON corrompido foram retidos nas 14
combinações sondadas, com edição semântica recusada sem mutação.

**As 13 combinações C2 selecionadas são:**

| Formato | Versões |
| --- | --- |
| DWG | AC1015, AC1018, AC1021, AC1024, AC1027, AC1032 |
| DXF texto | AC1014, AC1015, AC1018, AC1021, AC1024, AC1027, AC1032 |

DWG R14 bruto sem `OCS_HEADER_INSUNITS` perde INSUNITS 4 → 0 no codec fixado.
A regressão explícita comprova duas passagens, diagnóstico `MEC_INVALID_UNITS`
e recusa atômica de anotações métricas, sem inferir unidades. No controle real,
os bytes legados são escritos por `document::Dwg` e lidos por `ocs_io`.
**Esse caso não é C2 aprovado.** A nova preservação R14 com registro próprio
em [ocs_save](../../crates/ocs_save/src/legacy_dwg_units.rs) é outra entrega;
esta F0 não promove automaticamente essa capacidade para a matriz.

## Reproduzir

No checkout `OpenCADStudio/`, com as dependências do lock disponíveis:

```sh
OCS_F0_EVIDENCE_DIR=/tmp/opencad-f0-evidence/composed-ac1032 \
  cargo test --locked --offline -p ocs_session \
  --test mechanical_f0_history_copy -- --nocapture

OCS_F0_EVIDENCE_DIR=/tmp/opencad-f0-evidence/io-capabilities \
  python3 docs/mechanical/fixtures/f0/run_validation.py combined-frozen \
  python3 docs/mechanical/fixtures/f0/run_all.py
```

O segundo comando executa a suíte nativa e o consumidor real sequencialmente.
O runner registra os códigos originais e falha também para processo encerrado
por sinal; seis cenários desse comportamento foram verificados separadamente.
O consumidor externo reutiliza as resoluções/patches/perfis do checkout,
sem introduzir dependência cíclica entre `ocs_session` e `ocs_io`.

## Revisões e evidência durável

A execução composta conservou os hashes antes/depois. A execução I/O final
conservou **24 arquivos** antes/depois, incluindo helpers de I/O/save e fixture;
a coordenação conferiu igualdade com os arquivos correntes ao receber o resultado.
O checkpoint anterior de 17:52 teve corrida de fontes e permanece histórico,
sem sustentar a conclusão final. Versões exatas, comandos e hashes completos
estão nos metadados, no [relatório I/O](F0_PERSISTENCIA.md) e no manifesto da fixture.

Codec fixado: `opencaddocument@78f2bc0290c30343117badc47340607285927048`,
`acadrust@0ae3e9a9abe616487665b7fa60facb9a36aac916`.

No cofre `/home/rogerio/GDrive/Obsidian Nuvem/Desenvolvimento/OpenCADStudio/`:

- Nota `53 Mecânica - F0 implementação e validações`: aceite, histórico e limites.
- `anexos/validacoes/2026-12-09-mecanica-f0-composta-1750/`: execução composta,
  fontes, mapas, arquivos e manifesto SHA-256.
- `anexos/validacoes/2026-12-09-mecanica-f0-io-1803/`: matriz final, snapshots,
  artefatos, checkpoint com corrida, falhas anteriores e manifesto SHA-256.
- `anexos/validacoes/2026-12-09-mecanica-f0-benchmark-1710/`: baseline inicial.

## Limites e continuidade

Cópia validada: ocorrência folha independente, model space, milímetros,
translação, LINE e anotações geradas da fixture. Não inclui comando UI de cópia,
assemblies, escala/rotação, WBLOCK/INSERT/ARRAY/XREF ou semântica genérica COPY.
O host mecânico teve testes próprios de comandos/dirty/undo/redo, registrados
pela F1; isso não substitui inspeção visual ou aceite do produto.

Benchmark inicial release: 10 mil ocorrências/20 mil vistas, 50 amostras por
fase, consulta BOM p95 **3,422100 ms** no checkpoint de 17:10. Não é medição
de inserção interativa nem gate de desempenho. O check wasm desse checkpoint
cobre domínio/lib+example, não execução no navegador ou o aplicativo inteiro.

Arquitetura mecânica: camada 1, domínio sem dependências de UI/I/O e nenhuma
dependência ascendente detectada. O gate global do checkout ainda registrou
crates elétricos sem camada; não foi declarado aprovado por esta entrega.
Revisão normativa, piloto real, aparência/plotagem, CAD externo e expansões
permanecem nas fases correspondentes. Próximo passo: concluir o aceite F1 e
suas validações próprias, preservando estes testes como regressão da fundação.
