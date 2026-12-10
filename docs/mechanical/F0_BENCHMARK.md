# F0 — baseline reproduzível de BOM plana

O [example f0_benchmark.rs](../../crates/ocs_mechanical/examples/f0_benchmark.rs)
mede a consulta pública `MechanicalDocument::try_bom()` e, separadamente, a
construção dos DTOs de uma massa determinística. É um baseline inicial, sem gate
de tempo. Executa somente domínio e `std`; não depende de UI, GPU, codec, catálogo,
rede, relógio de parede ou biblioteca de benchmark. `std::time::Instant` mede
durações; data/hardware/toolchain são capturados pelo procedimento externo.

Referências: [plano §12.3](PLANO_IMPLEMENTACAO_MECANICA.md),
[decisões F0](F0_DECISOES.md) e [persistência, outro escopo](F0_PERSISTENCIA.md).

## Dataset e configuração fixa

Identificador `f0-flat-bom-v1`; geração aritmética, sem aleatoriedade nem seed.

| Campo | Valor |
| --- | --- |
| Definições | 1.000, IDs 1–1.000 |
| Ocorrências físicas | 10.000, IDs 1–10.000, sem pais |
| Distribuição | definição `(índice % 1000) + 1`, dez ocorrências por definição |
| Vistas | duas por ocorrência, 20.000; não contribuem para quantidade |
| Entidades opacas | um handle por ocorrência e por vista; faixas 1–10.000 e 10.001–30.000 |
| Propriedades | código `F0-0000`…`F0-0999`, revisão `A`, material `TEST-MATERIAL-(i % 4)`, variante `V(i % 8)` e descrição autoral |
| Numeração | 1–1.000 já atribuída por definição; `fixed=false` |
| Schema/perfil | schema atual 1, perfil `None`; nenhum catálogo normativo |
| Lista/balão/estrutura | nenhum; BOM plana, sem expansão de conjunto |
| Esperado | 1.000 linhas, quantidade 10 por linha, total físico 10.000 |
| Checksum de referência | `585f3b24771fb406` |

A construção faz alocações de strings/vetores e preenche DTOs públicos, como carga
de massa já numerada. **Não mede** inserção interativa de 10.000 peças, validação
de cada comando ou `refresh_bom()` após cada inserção. Esta distinção é necessária
para não atribuir o custo de construção ao fluxo de edição real.

## Método

Padrão: cinco aquecimentos e 50 amostras por fase; opções `--iterations N` e
`--warmup N`. O programa rejeita builds com `debug_assertions`, iterações fora de
1–10.000 e aquecimentos acima de 10.000. Erro de domínio ou resultado incorreto
interrompe a execução; não existe corte por duração.

1. Construir documento de consulta, executar auditoria do domínio e comparar a
   BOM inicial com expectativas independentes: propriedades/chave, número, dez
   contribuintes exatos por linha e total físico.
2. Aquecer ambas as operações cinco vezes, fora das amostras.
3. Medir 50 construções independentes. Intervalo começa antes de `dataset()` e
   termina após retorno protegido por `black_box`; consulta de controle, validação,
   checksum, destruição e impressão acontecem depois do cronômetro.
4. Medir 50 consultas sobre o mesmo documento imutável residente. Cada intervalo
   inclui agregação, ordenação, verificação feita internamente por `try_bom()` e
   alocação das linhas retornadas. Exclui construção, validação externa, checksum,
   impressão e destruição do resultado.
5. Consumir entrada/saída com `std::hint::black_box`. Após cada intervalo, verificar
   todas as linhas/contribuintes contra a expectativa e calcular FNV-1a com
   inteiros little-endian e strings UTF-8 prefixadas pelo tamanho. O checksum
   contempla campos das chaves/propriedades, quantidades, numeração e IDs; não é
   hash aleatório de processo nem comparador de bytes de arquivo CAD.
6. Imprimir amostras em nanossegundos e p50/p95 por **nearest rank**: ordenar N
   durações, selecionar posição `ceil(p*N/100)` começando em 1. Com N=50, p50 é a
   25ª e p95 a 48ª amostra; sem interpolação, média de rodadas ou descarte de outlier.

A fase de construção é executada antes da fase de consulta. As medições são de
um processo e uma thread; não são requisições simultâneas. Compilação e startup
ficam fora dos intervalos. Não há medição de memória nem teste de pressão.

## Reproduzir

No checkout `OpenCADStudio/`, com toolchain e dependências do lock disponíveis:

```sh
CARGO_TARGET_DIR=/tmp/opencad-f0-benchmark-target \
  cargo run --offline --locked --release -p ocs_mechanical \
  --example f0_benchmark -- --iterations 50 --warmup 5

# Somente compilação/check, quando o target estiver instalado:
CARGO_TARGET_DIR=/tmp/opencad-f0-benchmark-target \
  cargo check --offline --locked --release -p ocs_mechanical \
  --target wasm32-unknown-unknown --lib --example f0_benchmark

python3 scripts/arch_check.py report --markdown
```

O target separado evita disputar o cache geral das outras frentes; o exemplo é
descoberto automaticamente pelo Cargo, sem alterar manifests/lock. `--offline`
exige dependências já disponíveis; fora desta máquina pode ser necessário obtê-las
previamente, preservando o lock. Antes de comparar outra rodada, registrar versão
do dataset, hashes dos fontes/configuração, comando, ambiente, horário e hardware.

## Evidência local executada

Base: `feature/electrical`, HEAD
`05c350046a2d7cc4c7008f3814764430e078f48d`, **com alterações locais**, incluindo
trabalho simultâneo de Mecânica/Elétrica. Os resultados não correspondem ao HEAD
limpo: os hashes antes/depois da execução estão em `benchmark.command.json` e
`wasm.command.json` no diretório de evidências abaixo.

| Ambiente | Registro |
| --- | --- |
| CPU | Intel Core Ultra 7 265U, x86_64, 14 CPUs lógicas reportadas pelo sistema |
| RAM visível | 33.078.108.160 bytes; não significa memória livre ou reservada ao benchmark |
| Sistema | Linux `7.3.4+deb13-amd64`, GNU/Linux |
| Rust | `rustc 1.100.1 (20ddd0171 2026-11-25)`, LLVM 23.1.5 |
| Cargo | `cargo 1.100.1 (3acc79c0c 2026-11-05)` |
| Build | `--release`, perfil raiz `strip=true`; otimizações padrão release; sem RUSTFLAGS ou overrides de opt-level/LTO/codegen-units herdados nesta rodada |
| Targets instalados | `x86_64-unknown-linux-gnu`, `wasm32-unknown-unknown` |

Rodada final **09/12/2026, 17:10:32–17:10:35 (Brasília)**: exit 0, API falível,
50 amostras válidas por fase, checksum `585f3b24771fb406`. Hashes antes/depois
iguais durante ambos os comandos. O `document.rs` executado tem SHA-256
`737000c06f26972819250dad62497c278e0587a41aacefa128f1ec21ce1d8f5f`;
o manifesto de evidências registra os demais arquivos. A rodada original de
17:04 e a intermediária da mudança de API ficam preservadas para rastreabilidade,
sem misturar percentis entre revisões.

| Fase | Amostras | p50 | p95 | Estado |
| --- | ---: | ---: | ---: | --- |
| Construção de DTOs | 50 | 0,488581 ms | 0,705706 ms | validado nesta massa |
| Consulta `try_bom()` | 50 | 3,189306 ms | 3,422100 ms | validado nesta massa |

Construção: mínimo 0,436803 ms, máximo 0,766901 ms. Consulta: mínimo 3,089058 ms,
máximo 3,455977 ms. As amostras originais estão em nanossegundos nos logs.

Não foram controlados afinidade, governor/frequência, temperatura, carga dos
outros processos ou caches do sistema; havia builds de outros workers nesta
máquina compartilhada. Reportar dispersão real e repetir em ambiente controlado
antes de fazer comparação de regressão ou definir orçamento de produto.

**Compilação WebAssembly:** `cargo check` release para lib+example concluiu com
exit 0 às **17:10:35 (Brasília)**, com os mesmos hashes de fontes da rodada nativa
e sem mudança durante o comando. Compilar não executa `Instant` num runtime wasm, não mede
latência web e não valida integração com navegador/worker. O domínio de produção
continua sem clock; o relógio pertence somente ao example.

**Arquitetura:** `arch_check.py report --markdown`, executado nesta revisão,
retornou 0 e reportou **zero pares/arquivos de dependência ascendente**, porém
indicou `ocs_electrical` e `ocs_electrical_db` sem camada. `ocs_mechanical` está na
camada 1 e seu manifesto de produção depende apenas de serde. O comando `report`
é diagnóstico, não gate CI; não foi executado `diff` contra checkout-base e não
há aprovação global de arquitetura. Não foram editados `arch_check.py` ou RULES
por este worker.

## Logs e limites

Evidências locais em `/tmp/opencad-f0-evidence/` (temporárias, devem ser arquivadas
pelo coordenador junto ao registro da sessão):

Arquivamento concluído pela coordenação às **17:14 (Brasília)** no cofre
`Desenvolvimento/OpenCADStudio/anexos/validacoes/2026-12-09-mecanica-f0-benchmark-1710/`:
35 arquivos de logs, metadados, snapshots e procedimento, com manifesto `SHA256.json`.
Hashes dos fontes/configuração correntes conferidos contra a rodada final: iguais.
As rodadas anteriores foram preservadas com seus nomes próprios; somente a rodada
final estável de 17:10:32–17:10:35 sustenta os percentis acima. Registro temático:
nota `53 Mecânica - F0 implementação e validações` no Obsidian.

- `benchmark.stdout.log`: dataset, checksum, 100 amostras e sumários finais.
- `benchmark.stderr.log`: compilação/execução Cargo; `benchmark.command.json`:
  comando, horário de Brasília, ambiente controlado, exit code e SHA-256 antes/depois.
- `wasm.stdout.log`, `wasm.stderr.log`, `wasm.command.json`: check da revisão final.
- `benchmark.initial.*`, `wasm.initial.*`: primeira API, anterior a `try_bom`.
- `benchmark.api-transition.*`, `wasm.api-transition.*`: transição; o arquivo
  `document.rs` mudou durante a medição nativa, portanto não é baseline estável.
- `samples-verified.json`: recálculo independente dos percentis a partir das 100
  amostras; `review.json`: formatação/links e conferência dos hashes contra o checkout.
- `rustc.log`, `cargo.log`, `hardware.log`, `memory.log`, `kernel.log`, `targets.log`,
  `git-head.log`, `git-status-before.log`, `environment.json`, `architecture.log`:
  ambiente e diagnóstico do checkout.
- `run_benchmark.py`: wrapper local que preserva as rodadas anteriores e captura
  configuração/hashes. O procedimento portátil oficial é o comando Cargo acima.

O baseline valida esta massa e a contagem/saída observada. Não valida persistência,
histórico, cópia, balões/TABLE, UI, desempenho de catálogo, associatividade,
regeneração, perfil/símbolos ou interoperabilidade externa.

A meta proposta de BOM p95 <1 s do plano **não se tornou gate**. As propostas de
consulta de biblioteca <200 ms, fixador <100 ms e prévia <33 ms também permanecem
sem medição nesta entrega. Um número baixo neste dataset não libera F1/F2,
substitui aceite de produto nem garante responsividade.

Na conferência histórica de **17:13 (Brasília)**, `F0_PERSISTENCIA.md` ainda não
havia sido entregue. A integração posterior concluiu a F0 técnica com prova
composta 27/27 e I/O 19/19 + 3/3, documentados em [F0_VALIDACAO](F0_VALIDACAO.md).
Essa conclusão não muda a revisão nem o alcance do benchmark de 17:10 acima.
