# Demonstrações do gate Elétrica

Estado em 09/12/2026: fixtures e oracles preparados; inclusão de
`#[cfg(test)] mod ui_gate_demo_tests;` em `src/app/electrical/mod.rs` conferida por inspeção
às19:56 Brasília. Execução host da revisão atual ainda pendente.
Não são prova de GUI, browser nem aceite integral F0/F1.

## F0: desenho e relatórios com oracle autorado

`f0-demo.json` define uma escada, duas bobinas e um contato. Os dois CSVs esperados foram
escritos a partir dos valores e referências especificados, sem copiar saída da implementação.
Incluem UTF-8 e uma descrição com vírgula para exercitar o escape CSV.

No checkpoint compilável, em cópia de fontes e target isolados (escolha diretórios próprios):

```sh
OCS_UI_GATE_DEMO_DIR="$HOME/.cache/opencad-ui-gate-demo" \
CARGO_TARGET_DIR="$HOME/.cache/opencad-ui-gate-host-target" \
RUST_MIN_STACK=67108864 ICED_TEST_BACKEND=tiny-skia \
cargo test --locked -p OpenCADStudio --lib -- \
ui_gate_demo_tests --test-threads=1 --nocapture
```

Os testes pertencem à biblioteca (`src/lib.rs`); o alvo `--bin OpenCADStudio`
não inclui esses testes internos da aplicação. O filtro deve executar **dois testes**,
sem ignorados; uma execução com zero testes não valida a demo:

- `f0_demo_save_reopen_matches_authored_csv_and_preserves_guids`: cria o desenho pelo host,
  exige sucesso do save e open, arquivo físico não vazio, símbolos/configurações/referências,
  comparação exata dos CSVs antes e depois e GUIDs associados ao tipo/posição de cada objeto.
- `f0_demo_save_failure_is_an_error_and_creates_no_drawing`: destino com arquivo usado como diretório pai
  deve produzir erro e nenhum desenho; evita aceitar falha de save como geração de demo.

Sem a variável opcional de saída, os testes continuam executando em diretório temporário.
Não há retorno silencioso por ausência de variável. Com a variável, cada execução cria uma
subpasta nova `f0-demo-*` e informa o caminho; um arquivo antigo não pode satisfazer o save.
A saída persistida contém DWG, DXF e
seis CSVs reais. Compare os hashes e fontes before/after da execução; abrir um DWG antigo
não valida o checkpoint atual.

Para revisão GUI, abra `f0-demo.dwg`, execute `AECOMPONENTVIEW` e confirme K100/K101,
agrupamento PLANTA → Q1/Q2, busca `Contato`/`REL-02`, duplo clique/Zoom e edição pelo menu.
Abra outro desenho e confirme isolamento de filtro, seleção e edição; execute Undo/Redo.

## F1: cenário de vinte folhas

`f1-20-sheet.scenario.json` é uma **especificação de fixture**, ainda não um `.ocep` completo.
O host deverá materializar os vinte DWGs, o manifesto e SQLite permanente com a identidade
da sessão. O arquivo contém os dados e oracles de pai/filhos, sinais, função não colocada,
tarefa pendente, rebuild, cópia, ZIP e recuperação idempotente. Não usar apenas o parser de
manifesto para aceitar esses critérios.

`f1-20-sheet-import.wdp` é um exemplo autorado UTF-16LE/BOM com acentos, vinte caminhos,
descrições e prefixos `?[12]`/`+[1]`. Importar deve exigir os desenhos reais ou informar
explicitamente sua ausência. WDP não representa todas as identidades/propriedades nativas:
o exportador deve apresentar as perdas e conservar o projeto nativo.

O roteiro completo de GUI e a matriz F0/F1 ficam no relatório de validação da sessão
`f0-eletrica-gate-20261209/ui-report.md`, mantido fora do repositório com as notas do projeto.
