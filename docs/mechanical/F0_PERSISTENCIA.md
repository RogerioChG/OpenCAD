# F0 / MEC-001 — persistência mecânica

**Estado: frente I/O entregue e validada no escopo de 13 combinações C2.**
Execução final em **2026-12-09 18:03:43–18:03:57 (Brasília)**: **19/19 testes
nativos e 3/3 reais aprovados**, saída 0, zero ignorados ou filtrados. Os 24
fontes capturados ficaram idênticos antes/depois e coincidem com o freeze de
produção. O aceite integrado MEC-001/F0 cabe à coordenação, reunindo as outras
frentes; esta evidência não equivale a validação de UI ou CAD externo.

A coordenação concluiu a revisão integrada da **F0 técnica/MEC-001 no escopo
selecionado** após esta execução e a prova composta de 27 testes. Consulte
[F0_VALIDACAO](F0_VALIDACAO.md) para o resultado consolidado e seus limites.
Evidências duráveis no cofre: nota `53 Mecânica - F0 implementação e validações`,
diretório `anexos/validacoes/2026-12-09-mecanica-f0-io-1803/`, com manifesto SHA-256.

O comando final foi:

```sh
OCS_F0_EVIDENCE_DIR=/tmp/opencad-f0-evidence/io-capabilities \
  python3 docs/mechanical/fixtures/f0/run_validation.py combined-frozen \
    python3 docs/mechanical/fixtures/f0/run_all.py
```

Log: `/tmp/opencad-f0-evidence/io-capabilities/combined-frozen.log`.
Revisão, comando, Brasília, dirty e os 24 hashes estão em `combined-frozen.json`;
as cópias exatas dos fontes estão em `combined-frozen-sources-before/after`.
`F0_SUITE` terminou com `native_exit = 0` e `real_io_exit = 0`.

## Revisão e contrato exercitado

Checkout compartilhado `feature/electrical`, HEAD
`05c350046a2d7cc4c7008f3814764430e078f48d`, com alterações locais preexistentes e
implementação F1 simultânea. Não foi criado commit. Cada execução registrada
pelo runner inclui horário de Brasília, estado Git antes/depois e SHA-256 dos
fontes mecânicos e da fixture, para não atribuir evidência a outra revisão.

- `opencaddocument`: `78f2bc0290c30343117badc47340607285927048`.
- `acadrust` transitivo: `0ae3e9a9abe616487665b7fa60facb9a36aac916`.
- Leitura/escrita do domínio: APIs públicas
  `ocs_session::mechanical::{load_document, store_document}`.
- Codec: `document::{Format, Dwg, Dxf}`; consumidor separado para o caminho
  `ocs_io::io::{save_to_bytes, load_bytes}` sem dependência cíclica na sessão.

## Fixture e critério

Fonte reproduzível e expectativa independente em
[fixtures/f0/](fixtures/f0/README.md). Dados inteiramente autorais, em milímetros:
três definições, três ocorrências físicas, uma vista adicional da placa,
duas linhas de BOM (placa = 1; pinos = 2), TABLE 3 × 7, um balão
TEXT + CIRCLE + LEADER, oito entidades principais. A construção usa as ações
públicas da sessão para perfil, referência, segunda vista, lista e balão.

O teste exige duas gravações/reaberturas por caso, limpando o cache de registros
DWG com passagem mutável explícita antes de cada escrita (clone sozinho
compartilha Arcs). Compara domínio completo, IDs, handles de
entidades e grafo de extensão, proprietários, payload STATE exato, marcadores
mecânicos e autorais, XDATA, unidades, geometria, células e dimensões da TABLE.
O inventário do balão exige os handles CAD tipados 340 (círculo) e 341 (LEADER)
no XRecord do TEXT, além do vínculo `Leader.annotation_handle` ao TEXT.
As quantidades, dimensões básicas e cabeçalhos têm expectativas explícitas.
Inspeciona a versão efetivamente reaberta. Hash de arquivo ou aparência não é
usado como prova de equivalência semântica.
Um caso adicional alterna DWG → DXF → DWG → DXF em AC1032, exigindo a mesma
identidade e significado nas quatro reaberturas do mesmo desenho.

Schema futuro deve preservar o payload integral e recusar edição sem alterar
o documento; JSON inválido, grupo XRecord inválido, registro incompleto e ID
duplicado têm testes de recusa sem mutação. Retenção de JSON inválido e schema
futuro é exercitada em duas regravações por formato/versão; duplicação de ID em
AC1032. Uma recusa de edição não é aprovação de interpretação do schema.

## Comandos e evidências

Primeira compilação iniciada em **2026-12-09 17:05:50 -03:00**:

```sh
cargo test --locked --offline -p ocs_session --test mechanical_f0_io --no-run
```

Log: `/tmp/opencad-f0-evidence/io/compile-initial.log`.
Resultado inicial: falha de integração antes dos testes, com oito erros no
módulo de sessão (contrato `try_bom`/`update_parts_lists` ainda anterior à
correção em paralelo, e `EntityType::Table` recebendo `Table` em vez de
`Box<Table>`). Responsável pela sessão notificado. A compilação inicial por si
só não é teste executado e não constitui falha medida de codec.

Runner reexecutável que registra comando, Brasília, branch/HEAD, dirty e fontes:

```sh
python3 docs/mechanical/fixtures/f0/run_validation.py session-matrix \
  cargo test --locked --offline -p ocs_session --test mechanical_f0_io \
  -- --nocapture --test-threads=1

python3 docs/mechanical/fixtures/f0/run_validation.py real-io-matrix \
  python3 docs/mechanical/fixtures/f0/run_real_io.py
```

Evidências ficam em `/tmp/opencad-f0-evidence/io/`: logs, metadados JSON,
arquivos DWG/DXF de cada passagem e snapshots semânticos. O coordenador é
responsável por preservá-las no cofre; esta frente não edita Obsidian.

## Matriz medida

Primeira execução: **2026-12-09 17:16:41–17:27:57 -03:00**, com espera pelo
target compartilhado e alterações F1 durante essa espera. `session-matrix.log`
registrou **13 testes aprovados e 6 falhas** (19 executados, zero ignorados).
É evidência intermediária; a projeção e a revisão F1 evoluíram depois.

- **DWG R14: perda real medida.** O arquivo começa com `AC1014`, preserva os
  dados mecânicos, mas `header.insertion_units` muda de 4 para 0 na primeira
  reabertura; `measurement` permanece 1. A auditoria pública retorna
  `MEC_INVALID_UNITS`. Evidências: `dwg_r14-pass1.dwg` e
  `dwg_r14-pass1-decoded.json`. O caso permanece estrito e falha; nenhuma
  recuperação implícita nem alteração de codec foi feita por esta frente.
- **DXF 2007/2010/2013/2018 e intercâmbio AC1032: projeção excessiva do teste.**
  O diff dos snapshots mostrou apenas adição de `ACAD_XREC_ROUNDTRIP` à TABLE.
  O codec fixado gera esse grafo para TABLECONTENT/TABLEGEOMETRY, conforme
  `acadrust/src/objects/table_entity_roundtrip.rs`; não é perda de registros
  OCS. A projeção foi corrigida para excluir somente essa extensão auxiliar,
  conservando o JSON integral reaberto nos logs e exigindo identidade/conteúdo
  de todos os registros OCS, estilos efetivos, células, dimensões e geometria.
  A nova execução inclui também as mudanças de estilo/inventário da F1.

Os casos cobrem DWG e DXF em R14/AC1014,
2000/AC1015, 2004/AC1018, 2007/AC1021, 2010/AC1024, 2013/AC1027 e 2018/AC1032,
exatamente os destinos DWG/DXF oferecidos em `ocs_io::io::SAVE_FORMAT_OPTIONS`.
DWT é outro nome para DWG e não constitui formato independente nesta prova.

### Codec direto com persistência pública da Session

A rodada com projeção corrigida completou em **17:39:44 -03:00**:
`session-projection-corrected.log`, **18 aprovados, 1 falha (DWG R14)**.
A reexecução do binário recém-compilado em **17:40:32–17:40:33 -03:00**,
`session-final.log`, repetiu o resultado com hashes de fontes estáveis.
O intercâmbio AC1032 completou DWG → DXF → DWG → DXF, quatro reaberturas.

O recorte explícito com `--skip dwg_r14` em **17:41:41–17:41:42 -03:00**,
`session-c2-selected.log`, aprovou 18 testes, zero falhas/ignorados e um caso
filtrado. É evidência histórica da seleção, **não o comando exigido para a
suíte normal nova**. A execução estrita completa permanece preservada.

### Caminho real de `ocs_io`

Compilação + execução **17:17:04–17:33:28 -03:00** em `real-io-matrix.log`;
reexecução do teste recém-compilado **17:34:20–17:34:21 -03:00** em
`real-io-final.log`, com hashes dos fontes antes/depois idênticos (ver JSON
homônimo). O comando Cargo anterior produziu o binário executado; não se usa
mera existência de um binário como evidência. Comando da baseline estável:

```sh
python3 docs/mechanical/fixtures/f0/run_validation.py real-io-final \
  target/debug/build/opencad-f0-real-io-proof/1ec07fce2ffe5d69/out/mechanical_f0_real_io-1ec07fce2ffe5d69 \
  --nocapture --test-threads=1
```

Resultado: **13/14 combinações preservaram toda a fixture em duas passagens**.
O teste agregado de fixture falha somente em DWG R14, pela perda de unidade
citada acima; o teste agregado de schema futuro/JSON corrompido passa em todas
as 14 combinações, com duas passagens e recusa de edição sem mutação. Cargo e
o binário retornam falha global (101) de propósito diante desse caso real;
nenhum teste é ignorado nem a perda é transformada em resultado aprovado.

| Versão | DWG Session/Format | DWG `ocs_io` | DXF Session/Format | DXF `ocs_io` |
| --- | --- | --- | --- | --- |
| R14 / AC1014 | **Fora C2: unidades 4 → 0** | **Fora da seleção F0; controle legado sem registro** | 2 passagens aprovadas | 2 passagens aprovadas |
| 2000 / AC1015 | 2 passagens aprovadas | 2 passagens aprovadas | 2 passagens aprovadas | 2 passagens aprovadas |
| 2004 / AC1018 | 2 passagens aprovadas | 2 passagens aprovadas | 2 passagens aprovadas | 2 passagens aprovadas |
| 2007 / AC1021 | 2 passagens aprovadas | 2 passagens aprovadas | 2 passagens aprovadas | 2 passagens aprovadas |
| 2010 / AC1024 | 2 passagens aprovadas | 2 passagens aprovadas | 2 passagens aprovadas | 2 passagens aprovadas |
| 2013 / AC1027 | 2 passagens aprovadas | 2 passagens aprovadas | 2 passagens aprovadas | 2 passagens aprovadas |
| 2018 / AC1032 | 2 passagens aprovadas | 2 passagens aprovadas | 2 passagens aprovadas | 2 passagens aprovadas |

DXF significa o formato texto efetivamente produzido. `ocs_io` cobre as APIs
de salvar/ler bytes, não a UI ou todo o fluxo de abertura finalizada do host.
O motivo medido da exclusão histórica DWG R14 é **unidade de inserção**, não
perda da TABLE. A nova preservação explícita no host é trabalho separado,
descrito abaixo, e não amplia a seleção C2 desta entrega para 14 combinações.

As saídas 2018 da segunda passagem foram preservadas em
[fixtures/f0/](fixtures/f0/README.md), com hashes e revisão em
`generated_manifest.json`. São fixtures próprias efetivamente executadas;
não comprovam compatibilidade com outro CAD.

### Seleção C2 e transição da suíte — checkpoint e fechamento

Por decisão coordenada após as execuções acima, a suíte padrão foi separada em:

- 13 combinações C2 com as mesmas exigências de equivalência, sem dispensar
  IDs, handles, dados, unidades ou estilos;
- regressão explícita de entrada DWG R14 legada, em cada caminho, com duas passagens e prova de
  `insertion_units = 0`, `MEC_INVALID_UNITS`, preservação de todo o restante e
  recusa atômica de `apply_metric_profile`, `create_parts_list` e
  `create_balloon`, sem inferir milímetros;
- diagnóstico estrito R14 opt-in via `OCS_F0_STRICT_R14=1`, mantendo a falha
  reproduzível enquanto a capacidade for incompatível.

Não há `ignore` nem necessidade de `--skip` na nova suíte normal. A seleção é
do contrato C2 comprovado; esta frente não implementou bloqueio do destino R14
na UI. O teste agregado `ocs_io` passou a separar a matriz positiva de 13 casos
e o diagnóstico R14 em testes distintos.

O checkpoint **17:52:04–17:52:21 -03:00** compilou/executou 19 testes nativos e
3 reais, todos aprovados, zero filtros/ignorados, `F0_SUITE` com dois retornos
0. Porém os hashes antes/depois mudaram em `ocs_io/src/io/mod.rs` e
`ocs_save/src/lib.rs` durante a execução. Essa captura **não valida o novo
caminho de recuperação de unidades**: é checkpoint da revisão efetivamente
compilada antes da mudança. Log/metadados em `io-capabilities/combined.*`;
fontes e diff preservados em `concurrent-source-change/` e no arquivo
`/tmp/opencad-f0-evidence/io-capabilities-checkpoint-1752.tar.gz`.

Após coordenação, a seleção F0 permanece em 13 combinações. Apenas o controle
R14 real foi ajustado: ambas as escritas usam `document::Dwg` cru e exigem
ausência de `OCS_HEADER_INSUNITS`, antes/depois de carregar por `ocs_io`.
Assim ele comprova que uma entrada legada sem metadados continua unitless e
recusa anotações métricas; não passa pelo novo `save_to_bytes` R14 e não faz
alegação sobre sua capacidade positiva. Esse ajuste foi compilado e executado
na baseline final `combined-frozen`, com duas passagens aprovadas, ausência do
registro comprovada e todas as recusas sem mutação verificadas. A suíte normal
permanece verde sem tornar DWG R14 um dos formatos C2 selecionados.

A preservação de unidade exata em
[legacy_dwg_units.rs](../../crates/ocs_save/src/legacy_dwg_units.rs) pertence à
tarefa separada do responsável pela sessão/persistência F1, chat
`orca_session_id:07c891eb-56eb-4575-8555-6a05e0f3cf75`. Não foi alterada por esta
frente. O responsável publicou freeze de produção às **17:56:26 -03:00** em
`/tmp/opencad-r14-insunits/production-freeze.json`; o runner passou a capturar
também o novo módulo e `ocs_web_worker/src/lib.rs`. Capturar fonte web não é
executar teste WebAssembly. As falhas estritas e baselines anteriores continuam
preservadas com suas revisões, sem atribuição aos novos fontes.

O slot coordenado foi liberado e o comando único acima executou os dois
caminhos sequencialmente, sem alteração de fontes durante a execução. Não foi
executado outro Cargo depois dele. A seleção e os limites da matriz da seção
anterior foram reconfirmados; histórico/cópia composto continua na frente própria.

A pasta nova evita sobrescrever as evidências históricas em `io/`; uma cópia
congelada também está em `/tmp/opencad-f0-evidence/io-baseline-pre-capability.tar.gz`.

#### Runner — falhas por sinal verificadas sem Cargo

Em **2026-12-09 17:48:12 -03:00**, `run_all.py` foi corrigido para retornar 0
somente quando ambos os subprocessos retornarem 0; qualquer código não zero,
inclusive sinal negativo, resulta em saída 1. `F0_SUITE` conserva os códigos
originais. Seis cenários com `subprocess.call` simulado passaram:
`[0,0]`, `[101,0]`, `[0,101]`, `[-15,0]`, `[0,-15]` e `[-9,-15]`.
Nenhum comando filho ou Cargo foi executado; isso valida o runner, não os
testes nativos/R14, cuja execução final é registrada separadamente acima.

```sh
OCS_F0_EVIDENCE_DIR=/tmp/opencad-f0-evidence/runner-check \
  python3 docs/mechanical/fixtures/f0/run_validation.py signal-status \
    python3 /tmp/opencad-f0-evidence/check_runner_signal.py
```

Evidências: `runner-check/signal-status.log` e JSON homônimo, dentro de
`/tmp/opencad-f0-evidence/`, com hashes antes/depois idênticos. SHA-256 do runner
verificado: `4573fbabe796850d5ac3632d957d732bdaecc7794235528dc1f4d95a3cffd357`.

### Fontes e artefatos da baseline final

Os hashes completos de todos os 24 arquivos também acompanham os desenhos em
[generated_manifest.json](fixtures/f0/generated_manifest.json). Referências
principais da execução final:

| Fonte | SHA-256 |
| --- | --- |
| `mechanical_f0_io.rs` | `a18627863eb718d785c495f2925d04c1fbbc911fdb20fe6c335c0e488476d2b3` |
| `fixtures/f0/fixture.rs` | `e9e2561b653a55ebb8a889af5e052ed82cecaf2ebe2e58b8d88995fd58a3d896` |
| `fixtures/f0/io_harness.rs` | `64ed420a8526de2196ec83ef5710d6dcade8971e4f30ab08d51873f59646241d` |
| Sessão `mechanical/mod.rs` | `7087b25d553bd6263c1a97ec7f8985f8f7d550db777633d41ff2b00bbfdcbfc4` |
| Sessão `mechanical/storage.rs` | `db99acf62fb8fa717d9fff1a9c26256c5c7823b1993ea8898b20c9364ebb5e44` |
| Domínio `document.rs` | `737000c06f26972819250dad62497c278e0587a41aacefa128f1ec21ce1d8f5f` |

Os quatro hashes da produção I/O/save/web capturados coincidem com
`/tmp/opencad-r14-insunits/production-freeze.json`; o novo módulo foi incluído
na captura, sem atribuir a esta frente a prova positiva de preservação R14
própria da tarefa separada. Os DWG/DXF AC1032 entregues foram atualizados com
a segunda passagem real desta baseline, com tamanhos e hashes no manifesto.
As falhas originais e a corrida de captura continuam preservadas nos arquivos
históricos; a execução final não as apaga nem as reclassifica retroativamente.

## Limites e próximos passos

Esta frente comprova I/O no recorte C2 selecionado; o aceite integrado F0 é
consolidado pelo coordenador com as outras evidências. Não há validação
de AutoCAD Mechanical, CAD externo, proxy proprietário, WebAssembly, aparência,
plotagem, desenho comercial, histórico ou cópia neste relatório. A fixture
prova o contrato mecânico próprio apenas nos formatos/versões aprovados pela
execução registrada; resultados históricos de outros harnesses não a substituem.
