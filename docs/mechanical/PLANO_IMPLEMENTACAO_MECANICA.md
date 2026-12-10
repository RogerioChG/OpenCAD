# Plano de implementação — aba Mecânica do OpenCADStudio

**Data da análise:** 09/12/2026. **Versão:** 1.0, proposta técnica.
**Base inspecionada:** `feature/electrical`, commit `05c350046`, pacote `2026.49.0`.
**Entrega deste trabalho:** pesquisa e plano; nenhuma ferramenta mecânica foi implementada nesta etapa.

> Atualização de implementação — 09/12/2026: a etapa de pesquisa acima é histórica.
> A **F0 técnica foi concluída no escopo validado de MEC-001**; consulte
> [resultados, formatos, comandos e limites](F0_VALIDACAO.md). Isso não aprova
> automaticamente F1, conteúdo normativo, produto completo ou compatibilidade ACM.

## 1. Objetivo e recomendação

Criar uma aba nativa **Mecânica** para desenho de fabricação, detalhamento de peças e conjuntos, conteúdo normalizado e documentação associativa. A primeira versão deve permitir concluir uma prancha mecânica 2D com furos, fixadores, cotas, símbolos, balões e lista de materiais, mantendo os dados coerentes após edição, desfazer e reabertura.

Adotar o AutoCAD Mechanical como referência funcional principal, confrontando seus fluxos com BricsCAD Mechanical, DraftSight Mechanical, ZWCAD MFG e FreeCAD. Aproveitar o CAD existente e desenvolver um domínio mecânico próprio, documentado e independente da interface. A aba será uma entrada para os mesmos comandos usados pela linha de comando e pela automação.

A implementação recomendada tem três patamares:

1. **MVP 2D utilizável:** configuração, referências de peças, BOM, lista, balões, furos e fixadores básicos, cotagem e símbolos essenciais.
2. **Detalhamento profissional:** conjuntos e vistas de componentes, ocultação 2D, tabelas de furos e ajustes, pranchas, conteúdo autoral e gerador de eixos.
3. **Expansões industriais:** projeto com múltiplos arquivos, documentação de sólidos 3D, geradores de máquinas, cálculos, chapas e integração de fabricação.

Os patamares 2 e 3 preservam uma arquitetura comum. Não se promete equivalência integral com qualquer produto nem compatibilidade semântica com todas as versões de DWG.

## 2. Método, fontes e alcance

O [caderno de pesquisa e fontes](PESQUISA_COMPARATIVA_FONTES.md) identifica URLs, versões, qualidade da evidência e efeitos sobre o plano. As referências `A`, `B`, `D`, `Z` e `F` abaixo apontam para esse caderno. Os requisitos `MEC-*`, nomes `OCM*`, módulos e estimativas são propostas deste plano, não recursos já existentes.

Foram examinados os principais grupos funcionais da documentação pública: configuração e normas; geometria; conteúdo e autoria; cotagem; símbolos; estrutura mecânica; referências e BOM; documentação; geradores; cálculos; interoperabilidade. A consulta priorizou Help 2026/2027 da Autodesk, usando tópicos 2022–2025 quando necessários e identificando sua versão.

**Limite de cobertura:** esta é uma análise ampla das famílias de recursos e dos tópicos citados. Não constitui leitura integral de toda página, idioma, versão histórica, vídeo, SDK ou norma dos fabricantes. Algumas páginas do DraftSight retornaram apenas a estrutura do portal; nesses casos, o caderno distingue evidência indexada de conteúdo diretamente lido. Nenhum produto comercial foi executado para medir seu comportamento.

Normas citadas no Help comprovam o que o fabricante documenta como suportado; não substituem a consulta autorizada ao texto normativo. Datas e revisões deverão ser reconfirmadas na implementação.

## 3. O que a comparação ensina

| Referência | Contribuição documentada | Decisão para o OpenCADStudio |
|---|---|---|
| AutoCAD Mechanical | Perfil de desenho, peças inteligentes, cotagem de fabricação, símbolos, estrutura, BOM e geradores. [A01](PESQUISA_COMPARATIVA_FONTES.md#a01), [A02](PESQUISA_COMPARATIVA_FONTES.md#a02) | Organizar o produto por fluxos completos e por objetos com significado mecânico. |
| BricsCAD Mechanical | Ambiente 2D, navegador de componentes e gerenciador de BOM; configuração de agrupamento e colunas. [B01](PESQUISA_COMPARATIVA_FONTES.md#b01), [B02](PESQUISA_COMPARATIVA_FONTES.md#b02), [B03](PESQUISA_COMPARATIVA_FONTES.md#b03) | Oferecer navegador e BOM editáveis; explicitar o critério de agrupamento. |
| DraftSight Mechanical / Toolbox | Referências de peças, balões, listas e revisões; os fluxos Mechanical e Toolbox têm particularidades. [D01](PESQUISA_COMPARATIVA_FONTES.md#d01), [D02](PESQUISA_COMPARATIVA_FONTES.md#d02), [D03](PESQUISA_COMPARATIVA_FONTES.md#d03) | Aceitar geometria preexistente e manter a identidade da peça independente dos balões. |
| ZWCAD MFG | Árvore de produto, manutenção de BOM entre desenhos, assistentes de ligação aparafusada e furos. [Z01](PESQUISA_COMPARATIVA_FONTES.md#z01) | Planejar índice de projeto e assistentes por tarefa após estabilizar o desenho individual. |
| FreeCAD | TechDraw para documentação de modelos; Assembly para montagem; FEM com etapas próprias. [F01](PESQUISA_COMPARATIVA_FONTES.md#f01), [F02](PESQUISA_COMPARATIVA_FONTES.md#f02), [F03](PESQUISA_COMPARATIVA_FONTES.md#f03) | Compartilhar identidade e referências entre 2D e 3D, mantendo documentação, montagem e análise como domínios distintos. |

### 3.1 Diferenças que precisam orientar o produto

- **BOM e lista desenhada têm papéis distintos.** A Autodesk permite várias BOMs e usa seus dados para produzir listas e balões. O OpenCAD terá uma definição de BOM e projeções gráficas dela. [A08](PESQUISA_COMPARATIVA_FONTES.md#a08)
- **Várias vistas podem representar a mesma peça.** A estrutura mecânica do AutoCAD organiza vistas sob componentes. Contar cada vista como ocorrência física produziria quantidades erradas. [A10](PESQUISA_COMPARATIVA_FONTES.md#a10)
- **Os produtos usam estratégias diferentes de ocultação.** A documentação diferencia a alteração de geometria do `AM2DHIDE` da abordagem associativa. O OpenCAD adotará, por padrão, representação derivada preservando a geometria-fonte. [A12](PESQUISA_COMPARATIVA_FONTES.md#a12)
- **A norma tem revisão.** As novidades 2027 incluem revisões de GD&T ASME e de arestas ISO, preservando revisões anteriores. Cada objeto do OpenCAD guardará a revisão usada em sua criação. [A24](PESQUISA_COMPARATIVA_FONTES.md#a24), [A25](PESQUISA_COMPARATIVA_FONTES.md#a25)
- **Interoperabilidade tem limites declarados.** O Help do BricsCAD consultado especifica uma faixa de versões ACM suportadas mesmo no tópico V27. Adotar essa transparência, sem extrapolar capacidades para o codec do OpenCAD. [B01](PESQUISA_COMPARATIVA_FONTES.md#b01)

### 3.2 Fronteiras do escopo

O foco principal é documentação mecânica de fabricação 2D. Inventor/SOLIDWORKS completos, simulação multifísica, PDM/PLM corporativo, cinemática completa e CAM com pós-processadores são expansões independentes. Chapas e montagem 3D entram no horizonte, com estudo específico antes de implementação. Não confundir a estrutura de um conjunto 2D com um solucionador de juntas 3D.

## 4. Diagnóstico do OpenCADStudio

Inspeção estática do checkout, sem executar testes do aplicativo nesta pesquisa. Os links abaixo são evidências de implementação ou documentação existente, não certificação de todos os casos de uso.

| Base observada | Evidência local | Aproveitamento e lacuna |
|---|---|---|
| Workspace Rust, interface iced e crates por responsabilidade | [Cargo.toml](../../Cargo.toml), [regras de arquitetura](../architecture/RULES.md) | Criar domínio próprio e integrar pelas camadas existentes. |
| Registro de abas nativas por `CadModule` e `all_modules()` | [modules/mod.rs](../../crates/ocs_commands/src/modules/mod.rs), [registry.rs](../../crates/ocs_commands/src/modules/registry.rs) | Acrescentar `MechanicalModule`, grupos e ferramentas. Não foi encontrada aba Mecânica registrada. |
| Aba Elétrica nativa, motor independente e adaptador da aplicação | [electrical/mod.rs](../../crates/ocs_commands/src/modules/electrical/mod.rs), [app/electrical](../../src/app/electrical/mod.rs), [ocs_electrical](../../crates/ocs_electrical/src/lib.rs) | Reutilizar o padrão de integração. A fila estática global de requisições não deve ser repetida. |
| `DIM` já seleciona tipos de cotas e trata sobreposições | [dim_cmd.rs](../../crates/ocs_commands/src/modules/annotate/dim_cmd.rs) | Estender cotagem existente com política mecânica e ajustes, evitando segundo motor. |
| Entidade `Tolerance` e editor estruturado de GD&T | [tolerance_cmd.rs](../../crates/ocs_commands/src/modules/annotate/tolerance_cmd.rs), [editor](../../crates/ocs_ui/src/ui/window/geometric_tolerance.rs) | Acrescentar referência associativa, revisão e validações; não partir de um editor inexistente. |
| Associação de cotas através de viewports | [viewport-dimensions.md](../viewport-dimensions.md), [dimension_assoc.rs](../../crates/ocs_session/src/dimension_assoc.rs) | Reusar referência à entidade, caminho de bloco e viewport; respeitar limites publicados. |
| TABLE, estilos, leaders e extração de dados | [annotate](../../crates/ocs_commands/src/modules/annotate/mod.rs), [data_extract.rs](../../crates/ocs_commands/src/modules/annotate/data_extract.rs) | Reusar apresentação e edição; acrescentar procedência e sincronização da BOM. |
| Sessão, histórico, cópia e remapeamento de referências | [undo_recording.rs](../../crates/ocs_session/src/undo_recording.rs), [clipboard/kernel.rs](../../crates/ocs_session/src/clipboard/kernel.rs) | Incluir entidades e metadados mecânicos na mesma transação e nas rotinas de cópia. |
| XDATA e dicionários já usados | [block_metadata.rs](../../crates/ocs_session/src/block_metadata.rs), [dictionary_owners.rs](../../crates/ocs_model/src/entities/dictionary_owners.rs) | Prototipar persistência mecânica pequena em XDATA e registros estruturados em dicionários/XRecords. |
| Motor compartilhado de expressões e unidades | [ocs_expr](../../crates/ocs_expr/src/lib.rs) | Reusar lexer, AST e avaliação dimensional; adicionar ambiente de propriedades mecânicas. |
| Solver geométrico 2D | [ocs_constraints](../../crates/ocs_constraints/src/lib.rs) | Avaliar uso em conteúdo paramétrico; não assumir solver de montagem 3D ou de FEA. |
| Projeção de sólidos e HLR disponível | [ocs_solid/model.rs](../../crates/ocs_solid/src/model.rs), [solid_flatshot](../../src/app/model_ops.rs) | Base para vistas futuras. `flat_view` descarta trechos ocultos e `FLATSHOT` gera entidades; ainda é necessário modelo de vistas associativas. |
| DWG/DXF e serialização compartilhada | [ocs_io](../../crates/ocs_io/Cargo.toml), [ocs_save](../../crates/ocs_save/Cargo.toml), [auditoria histórica do codec](../cadcodec-reader-gaps.md) | Verificar a revisão atual com fixtures. Auditoria antiga não prova que cada lacuna continua aberta hoje. |
| Desktop e WebAssembly | [native-vs-web.md](../native-vs-web.md), [Cargo.toml](../../Cargo.toml) | Projetar núcleo mecânico em Rust portável. Recursos com processo externo exigirão adaptador desktop. |

**Lacunas centrais identificadas:** domínio de peça/ocorrência/vista; BOM mecânica associativa; conteúdo normalizado versionado; perfis mecânicos; associação genérica para símbolos e furos; estrutura e navegação de conjuntos; ocultação 2D por relações; assistentes e auditoria mecânica. A presença de primitivas e comandos genéricos reduz trabalho de infraestrutura, mas não entrega esses fluxos automaticamente.

## 5. Organização da aba e experiência de uso

### 5.1 Aba principal “Mecânica”

Identificador interno proposto: `mechanical`; título traduzido `Mechanical` → **Mecânica**. Posicionar junto de Civil/Elétrica no registro atual, preservando personalizações e atalhos existentes.

| Grupo | Ações principais | Disponibilidade |
|---|---|---|
| Preparar | Padrão do desenho, propriedades, camadas mecânicas, unidades | F1 |
| Desenhar | Eixos, marcas de centro, linhas auxiliares, padrões de furos, hachura de seção | F1/F3 |
| Conteúdo | Biblioteca, fixadores, furos, ligação aparafusada, perfis | F2/F3 |
| Editar | Editar objeto mecânico, copiar, substituir, regenerar, converter em geometria | F1/F3 |
| Cotar | Cota inteligente, série de cotas, ajustes, organizar, tabela de ajustes | F2/F3 |
| Símbolos | Rugosidade, solda, GD&T, datum, arestas, notas | F2/F3 |
| Conjunto | Referência de peça, navegador, componente, vistas, ocultação | F1/F3/F4 |
| Documentar | BOM, lista de materiais, balões, tabela de furos, prancha e revisão | F1/F3 |
| Engenharia | Eixo, mola, transmissão, propriedades de seção, cálculos | F4/F6 |
| Verificar | Diagnósticos, associações rompidas, atualização, exportar pacote | F1 em diante |

Na entrega inicial, mostrar apenas ações implementadas. Em telas estreitas, usar os mecanismos atuais de recolhimento e menus. Geradores e cálculos podem ficar no menu do grupo Engenharia para não dominar a aba.

### 5.2 Painéis e edição contextual

- **Navegador mecânico:** conjunto → ocorrências → vistas; seleção cruzada com o desenho; isolar, ocultar, renomear e localizar.
- **Biblioteca:** filtros por família, norma/revisão, tamanho e material; prévia; favoritos; conteúdo local e corporativo. Catálogo pesquisável sem baixar tudo na abertura.
- **BOM:** dados, agrupamento, filtros e numeração; seleção de linha destaca ocorrências físicas; campos derivados ficam identificados.
- **Propriedades:** código, revisão, descrição, material, parâmetros, quantidade, estado na BOM e procedência.
- **Diagnósticos:** código estável, gravidade, objeto, descrição e ação de localizar/corrigir; sem depender apenas de texto no console.

Duplo clique abre o editor específico do objeto. Inserção oferece prévia, teclado, captura de pontos e cancelamento sem alterar o documento. Valores numéricos aceitam unidades e respeitam a localidade. Ícones SVG são originais e as strings entram em `locales/*/opencadstudio.ftl`.

### 5.3 Fluxo obrigatório do MVP

1. Abrir desenho comum e ativar um perfil mecânico com unidades confirmadas.
2. Desenhar uma placa, inserir furos e fixadores da biblioteca mínima.
3. Identificar placa e fixadores como peças; associar uma segunda vista à mesma ocorrência.
4. Cotar o desenho e inserir rugosidade, uma referência de datum e um quadro GD&T simples.
5. Gerar BOM, lista TABLE e balões.
6. Alterar o comprimento de um fixador e mover um furo; atualizar geometria, quantidades e anotações afetadas.
7. Desfazer/refazer; salvar; reabrir; conferir equivalência semântica; exportar uma prancha PDF pelo fluxo existente.

## 6. Arquitetura proposta

### 6.1 Distribuição de responsabilidades

```text
Camada 6 — app/mechanical: coordenação da aplicação, diálogo e tarefas
                         entradas de automação existentes, futuramente adaptadas
Camada 5 — ocs_ui: painéis, editores, estados de apresentação e mensagens
Camada 3/4 — ocs_commands/modules/mechanical: ferramentas, CadModule e comandos
Camada 2 — ocs_session: estado por documento, transações, cópia e invalidação
           ocs_io: leitura/gravação e integração com o codec
           ocs_render: apresentação das entidades e representações derivadas
Camada 1 — NOVO ocs_mechanical: domínio, regras, geração e diagnósticos puros
Camada 0 — ocs_geom, ocs_expr; ocs_solid apenas nos adaptadores que precisarem
```

As linhas indicam responsabilidades, não uma cadeia em que o renderizador chama o codec. Preservar as regras existentes: renderização não depende de I/O; domínio não depende de UI, GPU, aplicação ou formatos de arquivo.

| Local proposto | Responsabilidade |
|---|---|
| `crates/ocs_mechanical/src/model.rs` | IDs, peças, ocorrências, vistas, relações e propriedades tipadas. |
| `.../standards/` | Perfis e revisões; políticas de camadas, anotação e validação. |
| `.../content/` | Manifestos, parâmetros, tabelas de tamanhos e receitas geométricas. |
| `.../bom/` | Escopo, agregação, numeração, regras de quantidade e consultas. |
| `.../associations/` | Referências de características e grafo de dependências. |
| `.../annotations/` | Notas, símbolos e projeções sem tipos iced. |
| `.../holes/`, `.../generators/` | Furos e geradores; saídas geométricas independentes do documento. |
| `.../audit/`, `.../schema/` | Diagnósticos, validação e migrações do domínio. |
| `crates/ocs_commands/src/modules/mechanical/` | Registro da aba e comandos sobre contexto/sessão. |
| `crates/ocs_session/src/mechanical/` | Adaptador domínio ↔ entidades/documento e estado reconstruível. |
| `crates/ocs_io/src/mechanical/` | Serialização e diagnóstico da interoperabilidade. |
| `src/app/mechanical/` | Coordenação que exigir acesso à aplicação; sem concentrar regras do domínio. |
| `crates/ocs_ui/src/ui/window/mechanical/` | Editores e painéis, seguindo os componentes da interface existente. |
| `assets/mechanical/` | Conteúdo autoral, perfis e manifestos; localização final validada em F0. |

Registrar `ocs_mechanical` como camada 1 em `scripts/arch_check.py` e atualizar a tabela de arquitetura. Inicialmente, não depender de `ocs_model`: usar DTOs próprios e converter na sessão. Assim não será necessário liberar dependência entre crates da mesma camada. Eventual extração de tipos comuns deve passar pela revisão arquitetural.

### 6.2 Comandos e transações

Todo comando recebe documento-alvo estável, parâmetros e revisão esperada do documento. Resolve referências, valida o domínio e produz um plano de alterações. A sessão aplica entidades, registros e referências como uma única transação; a interface recebe o resultado e os diagnósticos.

Operações compostas, como ligação aparafusada, precisam de uma etapa de desfazer que inclua peças, furos, hachuras afetadas, BOM e metadados. Se o histórico delta atual não cobrir algum objeto, usar o mecanismo de snapshot existente até ampliar a cobertura, sem realizar mutações fora do histórico.

Não usar uma fila global sem identidade de documento. Respostas de tarefas assíncronas só são aplicadas se documento, revisão e contexto ainda corresponderem à solicitação. Cancelar ou fechar o desenho invalida a tarefa.

### 6.3 Associatividade e regeneração

1. Capturar os objetos alterados em uma transação.
2. Invalidar dependentes por um índice reverso: geometria → característica → anotação/vista/tabela.
3. Recalcular dependências em ordem, com detecção de ciclos, orçamento de tempo e cancelamento.
4. Aplicar as saídas derivadas na mesma transação lógica da edição original.
5. Manter última representação válida se uma associação se romper, marcando o resultado como pendente ou órfão.

Não reanalisar o desenho inteiro a cada movimento do cursor. A prévia é temporária; os registros persistentes são gravados no aceite. No carregamento e na auditoria completa, reconstruir os índices a partir dos registros do documento.

## 7. Modelo de dados e regras invariantes

### 7.1 Entidades de domínio

| Tipo proposto | Conteúdo mínimo |
|---|---|
| `MechanicalDocument` | ID do documento, versão de schema, unidades, perfil fixado e revisão lógica. |
| `PartDefinition` | ID, código, revisão da peça, descrição, material, fabricante opcional, propriedades e origem. |
| `PartOccurrence` | ID próprio, definição, pai opcional, transformação, quantidade física e política de BOM. |
| `ComponentView` | ID, ocorrência, tipo de vista, entidades, espaço/layout e transformação gráfica. |
| `Feature` | ID, tipo de furo/rosca/rasgo, parâmetros dimensionais, hospedeiro e referências geométricas. |
| `Annotation` | ID, tipo, requisitos estruturados, estilo, revisão da norma e anexação opcional. |
| `FeatureReference` | Documento, caminho de ocorrência/bloco, entidade, característica e posição de validação. |
| `BomDefinition` | ID, escopo, filtros, agrupamento, colunas e política de numeração. |
| `BomItem` | Chave estável, ocorrências contribuintes, quantidade e número exibido; resultado derivado. |
| `PartsList` / `Balloon` | BOM de origem, chave do item, objeto gráfico e ajustes de apresentação. |
| `HideRelation` | Vistas/contornos de frente e fundo, prioridade, modo de representação e estado. |
| `CalculationRecord` | Método e versão, entradas com unidades, hipóteses, origem do material e resultados. |

### 7.2 Invariantes obrigatórios

- Definição, ocorrência física e vista têm IDs diferentes. Duas vistas da mesma ocorrência não duplicam quantidade.
- Um balão referencia um item de uma BOM específica. Seu texto não é a identidade da peça.
- A BOM conta ocorrências, não balões. Apagar um balão mantém a peça e sua quantidade.
- Uma peça aparece por referência simples ou como ocorrência estruturada no mesmo escopo; a conversão elimina a origem de contagem duplicada de forma transacional.
- A árvore de ocorrências não admite ciclos. Reutilizar definições não cria um ciclo na árvore de produto.
- Agrupamento padrão usa código, revisão, variante dimensional e material. Mudança em comprimento não pode fundir fixadores distintos por terem a mesma descrição.
- Número do item é um atributo de apresentação por BOM; renumerar não recria IDs. Números fixados pelo usuário precisam de tratamento de colisão.
- Visibilidade e escopo da BOM são políticas separadas. Ocultar uma peça não a exclui silenciosamente da lista.
- Quantidade manual, comprimento e área são modos explícitos, com unidade. O MVP limita a contagem automática a unidades inteiras de peças.
- Transformação gráfica de uma vista não altera dimensões físicas nem escala de fabricação da peça.
- Revisão de norma e versão do conteúdo ficam fixadas no objeto. Atualizar uma biblioteca instalada não muda desenhos existentes.

### 7.3 Comportamento de edição, cópia e compartilhamento

| Operação | Regra proposta |
|---|---|
| Copiar ocorrência | Novo ID de ocorrência, mesma definição e parâmetros; a quantidade aumenta. |
| Criar vista adicional | Novo ID de vista, mesma ocorrência; a quantidade se mantém. |
| Tornar peça independente | Nova definição; opção explícita de novo código/revisão. |
| Colar em outro documento | Remapear IDs e handles; resolver conflito de definição por origem, versão e conteúdo, não apenas nome. |
| Espelhar | Atualizar orientação de símbolos e roscas conforme tipo; variantes de mão diferente exigem decisão explícita. |
| Escala não uniforme | Impedir em conteúdo normalizado enquanto inteligente; oferecer conversão explícita em geometria. |
| Editar geometria gerada diretamente | Detectar divergência; oferecer regenerar, incorporar se possível ou desvincular. |
| Excluir hospedeiro | Excluir seus dependentes ou preservá-los como órfãos segundo ação explícita; fornecer desfazer completo. |
| `WBLOCK`, `INSERT`, `ARRAY`, XREF | Preservar ou remapear a semântica; casos sem suporte ficam diagnosticados e não incrementam contagem por suposição. |

## 8. Persistência e interoperabilidade

### 8.1 Formato próprio dentro do desenho

Usar entidades CAD comuns para a representação visual: linhas, arcos, polilinhas, blocos, atributos, DIMENSION, TOLERANCE, leaders, hachuras e TABLE, conforme capacidades verificadas do codec.

Proposta de dados:

- XDATA `OCS_MECHANICAL` para identificação curta: schema, ID do objeto, papel e referência ao registro principal.
- Dicionário de domínio `OCS_MECHANICAL` com XRecords para definições, relações, estilos e parâmetros. A API exata e a retenção em DWG/DXF serão comprovadas em F0.
- Handles como referências CAD tipadas, aproveitando remapeamento do núcleo de cópia; IDs de domínio remapeados pelo adaptador mecânico.
- Não embutir grandes catálogos em XDATA. O desenho leva os parâmetros e o subconjunto de conteúdo necessário à regeneração; o catálogo completo permanece fora.
- JSON de schema público para intercâmbio e diagnóstico, sem substituir a persistência interna autoritativa. Projeto externo `.ocmproj` apenas a partir de F5.
- Cache de BOM, busca e miniaturas é descartável e reconstruível. Não manter duas fontes da verdade para a mesma propriedade.

Cada pacote de conteúdo terá `id`, versão, licença, origem, unidades, família, revisão normativa, parâmetros, tamanhos válidos, receitas de vistas e hash. Conteúdo sem direito de redistribuição pode ser importado pelo usuário, mas não incluído no produto.

### 8.2 Contrato de compatibilidade por nível

| Nível | Objetivo | Condição de declaração de suporte |
|---|---|---|
| C0 — leitura visual | Mostrar geometria comum e proxies disponíveis | Fixture aberta com aparência e diagnóstico conhecidos. |
| C1 — edição geométrica | Editar entidades comuns sem semântica mecânica externa | Exportação explícita e relatório de objetos desconhecidos. |
| C2 — semântica OpenCAD | Preservar IDs, peças, BOM e associações próprias em DWG/DXF | Duas sequências de salvar/reabrir e equivalência semântica no codec fixado. |
| C3 — semântica ACM | Interpretar e regravar tipos mecânicos externos especificados | Fixtures autorizadas por versão/tipo e comparação no aplicativo de origem. |
| C4 — intercâmbio de engenharia | STEP, dados de estrutura, materiais e PMI quando disponíveis | Contrato separado por formato e conteúdo; teste de entrada e saída. |

O MVP deve alcançar C2 nos formatos efetivamente aprovados em F0. C3 é uma trilha separada; compatibilidade de nomes `AM*` não a comprova. STEP geométrico existente não implica suporte automático a BOM, restrições ou PMI.

Arquivos com objetos mecânicos externos desconhecidos precisam de diagnóstico na abertura. Até comprovar retenção, oferecer leitura e exportação para uma cópia geométrica, protegendo o original contra sobrescrita acidental com perda de inteligência.

### 8.3 Migração e casos adversos

Schema com versão maior desconhecida: preservar o payload e restringir edição semântica. Migrações conhecidas: validar antes/depois, operar em cópia lógica e integrar ao histórico quando houver mudança explícita. Guardar procedência de conversões.

Testar XDATA removida por outro CAD, bloco explodido, registro ausente, schema parcialmente corrompido, IDs duplicados, unidades indefinidas e XREF ausente. Não reconstruir identidade apenas por proximidade espacial. Oferecer reassociação com prévia.

## 9. Requisitos funcionais e backlog

Prioridades: **P0** = MVP; **P1** = patamar profissional; **P2** = expansão. Fases são definidas na seção 11. Cada item deve terminar com código, documentação e evidência do critério de aceite.

| ID | Prioridade/fase | Entrega e dependências | Critério de aceite essencial |
|---|---|---|---|
| MEC-001 | P0/F0 | Prova de persistência, histórico e cópia | Referência, TABLE e símbolo com dados próprios sobrevivem a duas reaberturas, cópia e desfazer. |
| MEC-002 | P0/F1 | Aba, registro e ajuda; depende 001 | Todos os botões apresentados executam ação real por comando; pt-BR e navegação por teclado. |
| MEC-003 | P0/F1 | Perfil, unidades, camadas e estilos; depende 001 | Aplicar duas vezes não duplica recursos; trocar perfil preserva objetos anteriores. |
| MEC-004 | P0/F1 | Referência e propriedades de peça; depende 003 | Identificar geometria existente; editar código/material com histórico completo. |
| MEC-005 | P0/F1 | BOM plana; depende 004 | Repetições físicas somam; segunda vista e segundo balão não somam. |
| MEC-006 | P0/F1 | Lista TABLE; depende 005 | Atualizar valores sem perder largura, estilo e posicionamento ajustados pelo usuário. |
| MEC-007 | P0/F1 | Balões e renumeração; depende 005 | Renumerar atualiza todos os balões da BOM; apagar balão não altera quantidade. |
| MEC-008 | P0/F1 | Auditoria inicial; depende 004–007 | Detectar ID duplicado, referência órfã, código ausente e lista desatualizada; localizar o objeto. |
| MEC-009 | P0/F2 | Biblioteca mínima e inserção; depende 003–005 | Selecionar tamanho válido, pré-visualizar e inserir peça regenerável com origem e versão. |
| MEC-010 | P0/F2 | Furos passantes, roscados e com rebaixo; depende 009 | Alterar diâmetro atualiza representação e nota; furo tem hospedeiro e não entra como peça na BOM. |
| MEC-011 | P0/F2 | Cotagem com política mecânica; depende 003 | Reusar DIM e associações; mudar perfil de apresentação sem mudar medida física. |
| MEC-012 | P0/F2 | Tolerância dimensional manual e GD&T simples; depende 011 | Valores estruturados, revisão fixada e associação ao hospedeiro persistem. |
| MEC-013 | P0/F2 | Rugosidade, solda básica, datum e nota; depende 003/012 | Mover hospedeiro move anexação; remover característica sinaliza ruptura. |
| MEC-014 | P0/F2 | Regeneração incremental e integração com edição; depende 004–013 | Fluxo MVP completo e equivalente depois de desfazer/refazer e reabrir. |
| MEC-015 | P1/F3 | Ajustes, limites e tabela de ajustes; depende 011/012 | Casos de borda das faixas nominais coincidem com dados revisados; origem da tabela identificada. |
| MEC-016 | P1/F3 | Tabela de furos cartesiana/polar; depende 010/014 | Mover/apagar atualiza coordenadas, rótulos e grupos; novos furos entram por seleção explícita ou filtro declarado. |
| MEC-017 | P1/F3 | Séries e organização de cotas; depende 011/014 | Seleção gera conjunto previsível; usuário controla espaçamento e mantém posicionamentos deliberados. |
| MEC-018 | P1/F3 | Ligação aparafusada; depende 009/010/014 | Conjunto coerente de fixadores e furos; um desfazer remove a operação inteira. |
| MEC-019 | P1/F3 | Biblioteca ampliada e autoria; depende 009/014 | Autor define parâmetros, tamanhos e vistas; importação valida schema, unidades e licença. |
| MEC-020 | P1/F3 | Prancha, carimbo, revisão e detalhe 2D; depende 003/014 | Escalas e campos coerentes em model/paper; PDF não inclui auxiliares não plotáveis. |
| MEC-021 | P1/F4 | Estrutura, navegador e vistas de componente; depende 004–007/014 | Conjunto com submontagens e múltiplas vistas mantém contagem e seleção corretas. |
| MEC-022 | P1/F4 | BOM hierárquica, fantasmas e exclusões; depende 021 | Multiplicação das quantidades por caminho; referências de contexto não somam. |
| MEC-023 | P1/F4 | Ocultação 2D associativa; depende 021/014 | Mover componente recalcula trechos; desfazer restaura; geometria original não é fragmentada. |
| MEC-024 | P1/F4 | Gerador de eixos; depende 009/019/021 | Seções e detalhes editáveis; vistas frontal/lateral derivam de uma definição. |
| MEC-025 | P2/F5 | Referências e índice de projeto; depende 021/022 | Ciclos e revisão externa alterada detectados; BOM reproduzível mesmo com arquivos ausentes. |
| MEC-026 | P2/F5 | Vistas 3D associativas, cortes e detalhes; depende 014/021 e prova HLR | Origem, projeção e referências estáveis; identidade rompida produz diagnóstico. |
| MEC-027 | P2/F6 | Molas e transmissões; depende 019/024 | Modo geométrico separado de dimensionamento; parâmetros e método persistentes. |
| MEC-028 | P2/F6 | Propriedades de seção e cálculos de engenharia; depende validação técnica | Casos analíticos e revisão independente; relatório com hipóteses, unidades e versão. |
| MEC-029 | P2/F6 | FEA 2D, opcional; depende 028 e estudo de solver | Equilíbrio, convergência e condições de contorno verificáveis; resultados obsoletos sinalizados. |
| MEC-030 | P2/F7 | Chapas, lista de corte e preparação de fabricação | Planificação calibrada por material/espessura; contornos de fabricação validados. |
| MEC-031 | P0→P2 | Interfaces sem UI, testes e documentação a cada fase | Operações de domínio repetíveis por harness sem janela; exposição pública de automação apenas com contrato próprio. |
| MEC-032 | P0→P2 | Matriz C0–C4 e regressões de troca | Toda alegação de compatibilidade indica versão do arquivo, tipo de objeto e fixture aprovada. |

### 9.1 Perfis, normas e camadas — MEC-003

Perfil = família normativa + revisão + unidade + projeção + regras de estilo. Sobrescritas empresariais ficam identificadas, sem se apresentarem como conformidade integral à norma base. O perfil controla papéis de camada, texto, seta, espessura, hachura, símbolo e tabela. Essa centralização é coerente com o gerenciamento automático de propriedades documentado pela Autodesk. [A03](PESQUISA_COMPARATIVA_FONTES.md#a03), [A04](PESQUISA_COMPARATIVA_FONTES.md#a04)

Papéis propostos: contorno, oculta, eixo, construção, rosca, cota, símbolo, hachura, plano de corte, moldura e anotação. Nomes iniciais `OCM_*`, com mapeamento configurável para convenções `AM_*` ou empresariais. Decidir pelo papel, não pela comparação literal do nome da camada.

Perfil inicial ISO métrico; ASME/ANSI e perfil empresarial brasileiro em seguida. Adaptação ABNT exige mapa norma por norma e edição por edição; não é suficiente traduzir um perfil ISO e chamá-lo ABNT.

| Família de requisito | Referência funcional constatada | Tratamento proposto |
|---|---|---|
| Tolerância geométrica | ISO 1101:2017 no Help; ASME Y14.5–2018 R(2024) nas novidades 2027 | Regras por revisão; subconjunto inicial explicitado. [A15](PESQUISA_COMPARATIVA_FONTES.md#a15), [A24](PESQUISA_COMPARATIVA_FONTES.md#a24) |
| Textura superficial | ISO 21920-1:2021 e ISO 1302:2002 documentadas | Suportar migração explícita, sem reinterpretar símbolo legado silenciosamente. [A16](PESQUISA_COMPARATIVA_FONTES.md#a16) |
| Soldagem | ISO 2553:2019 e revisões anteriores documentadas | Biblioteca por revisão e sistema; regras AWS como pacote separado. [A17](PESQUISA_COMPARATIVA_FONTES.md#a17) |
| Arestas | ISO 13715:2017 nas novidades 2027 | Preservar revisão e limites da indicação. [A25](PESQUISA_COMPARATIVA_FONTES.md#a25) |
| Ajustes, roscas, parafusos e formatos de folha | Famílias ISO/ASME/ABNT a detalhar | Criar inventário de normas e obter dados autorizados antes de publicar tabelas normativas. |

Troca de perfil altera padrões de criação futura. Migração de objetos existentes exige prévia de alterações e comando específico. Não converter globalmente cotas, símbolos ou revisões na abertura.

### 9.2 Biblioteca e recursos de fabricação — MEC-009/010/018/019

Biblioteca mínima proposta: seis famílias com amostras de tamanhos auditados: parafuso sextavado, parafuso de cabeça cilíndrica, porca sextavada, arruela lisa, pino cilíndrico e furo. Referências como ISO 4017, ISO 4762, ISO 4032 e ISO 7089 são candidatas de conteúdo, sujeitas à confirmação de edição e origem dimensional.

Priorizar famílias parametrizadas e tamanhos efetivamente revisados. Não usar os números comerciais de variantes dos concorrentes como meta de qualidade ou como licença para copiar catálogos. A Autodesk documenta conteúdo autoral com seleção de tamanhos e vistas, útil como referência de comportamento. [A06](PESQUISA_COMPARATIVA_FONTES.md#a06), [A07](PESQUISA_COMPARATIVA_FONTES.md#a07)

Campos: diâmetro nominal, passo quando aplicável, comprimento, material, classe, acabamento, norma/edição, representação e vista. Validações: tamanho disponível, unidade e combinação de parâmetros. Representar rosca de forma convencional por padrão; geometria helicoidal real é opção 3D posterior.

Um furo é característica de uma peça, com profundidade ou passante, diâmetro, rosca opcional, rebaixo/escareado e eixo. A nota deriva desses dados. Em geometria importada, um círculo só se torna furo semântico após classificação explícita.

Na ligação aparafusada, a escolha de comprimento disponível deriva das espessuras e da configuração; folgas e engajamento precisam de política documentada. A sugestão geométrica de comprimento não equivale a verificação de resistência da junta.

### 9.3 Cotagem e tabelas — MEC-011/015/016/017

Reusar DIM/DIMASSOC, estilos e editor existentes. Acrescentar seleção por característica, tolerância dimensional estruturada, unidade alternativa, símbolo de ajuste e organização em série. A referência de Power Dimensions combina reconhecimento, fabricação e escala, mas a implementação deve adaptar os recursos já presentes. [A13](PESQUISA_COMPARATIVA_FONTES.md#a13), [A14](PESQUISA_COMPARATIVA_FONTES.md#a14)

A tabela de ajustes deriva das cotas sem recalcular valores por texto formatado. Dados normativos têm origem, revisão, domínio nominal, unidade e casos de borda. Quando o banco ainda não estiver aprovado, aceitar desvios manuais e declarar que não houve cálculo normativo.

Tabela de furos: origem/UCS persistentes, posição cartesiana ou polar, etiqueta estável ou renumerável, tipo, diâmetro e profundidade. Oferecer conjunto explícito no primeiro incremento; descoberta automática por filtro é recurso posterior. O Help do AutoCAD distingue atualização dos furos existentes da inclusão de novos furos, que exige seleção. [A19](PESQUISA_COMPARATIVA_FONTES.md#a19)

Preservar ajustes manuais de largura, posição e quebra de tabela ao atualizar. Cotas associadas através de viewports devem reutilizar a compensação existente; não aplicar o fator de escala duas vezes.

### 9.4 Símbolos e notas — MEC-012/013

Cobertura planejada: rugosidade; solda; quadro GD&T; identificador de datum; alvo de datum; arestas; conicidade/inclinação; identificador de característica; notas; marcação/estampagem e união permanente conforme perfil aplicável. O conjunto de onze famílias aparece no Help da Autodesk. [A18](PESQUISA_COMPARATIVA_FONTES.md#a18)

Primeiro incremento: GD&T simples, datum identificador, rugosidade, solda básica e nota. Depois: múltiplos quadros, modificadores, alvos, limites de área e bibliotecas de favoritos. Guardar os campos estruturados, além da representação CAD.

Uma anotação pode ser livre ou anexada. Guardar referência geométrica, posição e deslocamento do texto. Mover o hospedeiro acompanha a anotação; editar o texto não desloca o vínculo; apagar a característica produz diagnóstico. Referências a datums passam por verificação de existência e unicidade no escopo.

### 9.5 BOM, conjunto e ocultação — MEC-005/021/022/023

BOM inicial plana do desenho; depois por seleção, prancha, conjunto e projeto. Campos padrão: item, código, revisão, descrição, quantidade, unidade, material e norma. Custo e massa ficam opcionais e indicam procedência.

Tipos futuros: primeiro nível, somente peças e hierárquica. Estado de ocorrência: normal, fantasma, referência ou excluída. Conjunto fantasma promove filhos; referência contextual não soma; quantidade de filhos multiplica pela ocorrência de cada pai. Massa desconhecida permanece desconhecida, sem virar zero.

A interface deve permitir ordenar e filtrar sem alterar identidade. Edição de campo escreve na origem correta: definição, ocorrência ou somente apresentação. Propriedade calculada não aceita sobrescrita silenciosa. Fórmulas usam AST e ambiente restrito do `ocs_expr`; sem executar código arbitrário de catálogos.

Ocultação: relações de frente/fundo por vista, prioridade e modos “tracejada”/“suprimida”. Operar apenas sobre contornos elegíveis; ignorar cotas, eixos e auxiliares. Contornos abertos, autointerseções e ciclos entre relações exigem diagnóstico ou seleção manual de máscara. O resultado é cache derivado, também respeitado em plotagem, exportação e seleção.

### 9.6 Pranchas e vistas — MEC-020/026

Reusar layouts, viewports, campos e impressão. Carimbo e revisão têm metadados próprios; revisão não se limita a uma nuvem gráfica. Detalhe 2D deve manter referência à fonte e escala física correta. A documentação da Autodesk mostra comportamentos diferentes para detalhes associativos e não associativos; o OpenCAD deve identificar o modo claramente. [A20](PESQUISA_COMPARATIVA_FONTES.md#a20)

Para documentação 3D: criar `DrawingView` com orientação, escala, origem do modelo, corte e modo de arestas. Estender o adaptador HLR para obter arestas visíveis e ocultas e informação de origem. A projeção atual é um ponto de partida, não uma implementação completa de documentação associativa.

Resolver identidade de arestas antes de associar cotas a projeções regeneradas. Guardar IDs estáveis quando o kernel oferecer suporte; em mudanças topológicas ambíguas, preservar a última geometria e pedir reassociação. Não vincular automaticamente à aresta espacialmente mais próxima.

### 9.7 Geradores, cálculos e chapas — MEC-024/027–030

- **Eixos:** definição ordenada de trechos cilíndricos/cônicos e detalhes; vistas e corte derivam do mesmo modelo. A edição de seções e a atualização entre vistas estão documentadas no gerador da Autodesk. [A21](PESQUISA_COMPARATIVA_FONTES.md#a21)
- **Molas:** desenho geométrico antes de seleção/cálculo; compressão primeiro, depois extensão, torção e prato. A separação “somente desenhar”/calcular é uma referência útil. [A22](PESQUISA_COMPARATIVA_FONTES.md#a22)
- **Transmissões:** correias, polias, correntes e rodas; engrenagem evolvente e came exigem especificações próprias, incluindo parâmetros de fabricação e limites do método. O recurso de came documentado usa diagrama de movimento. [A28](PESQUISA_COMPARATIVA_FONTES.md#a28)
- **Seções:** área, centroide e segundos momentos de área; depois flecha e esforços em casos de viga explicitamente suportados. Distinguir segundo momento de área de momento de inércia de massa.
- **Rolamentos e parafusos:** entradas e materiais rastreáveis, método e norma identificados, hipóteses e domínio de validade. Não inferir capacidade de carga apenas da forma geométrica. [A23](PESQUISA_COMPARATIVA_FONTES.md#a23), [A27](PESQUISA_COMPARATIVA_FONTES.md#a27)
- **FEA 2D opcional:** estudo de solver, malha, material, espessura, tensão/deformação plana, vínculos e cargas; relatórios de convergência e equilíbrio. A existência de FEA no Mechanical não obriga sua implementação no MVP. [A26](PESQUISA_COMPARATIVA_FONTES.md#a26), [F03](PESQUISA_COMPARATIVA_FONTES.md#f03)
- **Chapas:** espessura, raio, regra de dobra, fator K/tabelas, direção, alívio e planificação; após isso lista de corte, DXF de fabricação e aproveitamento. Não estimar planificação apenas por projeção. [B06](PESQUISA_COMPARATIVA_FONTES.md#b06)

Todo cálculo deve armazenar unidades, método, versão, hipóteses e origem de dados. Alteração de entrada ou geometria marca resultado como obsoleto. Disponibilização para uso de engenharia exige revisão especializada e validação numérica; resultados iniciais experimentais devem ser identificados como tal.

## 10. Comandos propostos e referências de vocabulário

`OCM*` é o prefixo canônico proposto. Nomes `AM*` na tabela são referências de migração de vocabulário; aliases só serão registrados quando o comportamento correspondente existir e não houver conflito. Não declarar execução de scripts ACM completos.

| Comando OpenCAD proposto | Referência no AutoCAD Mechanical | Fase |
|---|---|---|
| `OCMSETUP` | `AMSETUPDWG` | F1 |
| `OCMPARTREF`, `OCMPARTEDIT` | `AMPARTREF`, `AMPARTREFEDIT` | F1 |
| `OCMBOM`, `OCMPARTSLIST`, `OCMBALLOON` | `AMBOM`, `AMPARTLIST`, `AMBALLOON` | F1 |
| `OCMAUDIT`, `OCMUPDATE` | Auditoria/regeneração própria | F1/F2 |
| `OCMEDIT`, `OCMCOPY` | `AMPOWEREDIT`, `AMPOWERCOPY` | F1/F3 |
| `OCMCENTER`, `OCMCONSTRUCTION` | `AMCENTLINE`, `AMCONSTLINES` | F1/F3 |
| `OCMLIBRARY`, `OCMPARTINSERT` | `AMCONTENTLIB`, `AMSTDPLIB` | F2 |
| `OCMHOLE`, `OCMSCREWCONNECTION` | `AMTHOLE2D`, `AMSCREWCON2D` | F2/F3 |
| `OCMDIM`, `OCMAUTODIM` | `AMPOWERDIM`, `AMAUTODIM` | F2/F3 |
| `OCMFITS`, `OCMHOLECHART` | `AMFITSLIST`, `AMHOLECHART` | F3 |
| `OCMFCFRAME`, `OCMDATUM`, `OCMDATUMTARGET` | `AMFCFRAME`, `AMDATUMID`, `AMDATUMTGT` | F2/F3 |
| `OCMSURFACE`, `OCMWELD`, `OCMEDGE`, `OCMNOTE` | `AMSURFSYM`, `AMWELDSYM`, `AMEDGESYM`, `AMNOTE` | F2/F3 |
| `OCMTITLE`, `OCMREVISION`, `OCMDETAIL` | `AMTITLE`, `AMREVLINE`, `AMDETAIL` | F3 |
| `OCMCOMPONENT`, `OCMVIEW`, `OCMSTRUCTURE` | `AMSCREATE`, `AMSINSERT`, navegador | F4 |
| `OCMHIDE`, `OCMHIDEEDIT` | `AMSHIDE`, `AMSHIDEEDIT`; estratégia própria | F4 |
| `OCMSHAFT`, `OCMSPRING`, `OCMCAM` | `AMSHAFT2D`, `AMCOMP2D`, gerador de came | F4/F6 |
| `OCMSECTIONPROPS`, `OCMCALC`, `OCMFEA` | Ferramentas de cálculo | F6 |
| `OCMPROJECT`, `OCMEXPORT` | Projeto e pacote próprios | F5 |

Vocabulário verificado pelos mapas de comandos, pelos tópicos específicos e pelo ambiente 2D do BricsCAD. Detalhes de prompts, opções e efeitos colaterais de cada alias precisam de especificação antes da implementação. [A02](PESQUISA_COMPARATIVA_FONTES.md#a02), [A13](PESQUISA_COMPARATIVA_FONTES.md#a13), [A29](PESQUISA_COMPARATIVA_FONTES.md#a29), [B01](PESQUISA_COMPARATIVA_FONTES.md#b01)

Manter caminho de execução sem UI para todos os comandos. A futura exposição em MCP/REST/Python deve adaptar as entradas existentes com contrato, erros e testes específicos; este plano não altera endpoints públicos.

## 11. Fases, dependências e esforço

Estimativas de planejamento, em **pessoa-semana de engenharia**, incluem implementação, testes e documentação técnica. Não são compromisso de prazo. Conteúdo massivo, aquisição/revisão de normas e validação comercial externa podem acrescentar trabalho. Reestimar após F0.

| Fase | Entrega | Esforço estimado | Dependência/saída verificável |
|---|---|---|---|
| F0 — fundação comprovada | Fixtures, persistência, ID, transação, clone, arquitetura e benchmark inicial | 3–5 | Aprovar MEC-001; selecionar formatos C2 viáveis. |
| F1 — desenho com lista | Aba, perfil, referência, BOM plana, TABLE, balões, auditoria | 8–12 | Prancha com peças comuns editáveis, reabertura íntegra e duas vistas sem duplicação. |
| F2 — MVP de fabricação | Biblioteca mínima, furos, cotagem, símbolos essenciais e atualização incremental | 10–16 | Fluxo da seção 5.3 aprovado no desktop e no web aplicável. |
| F3 — detalhamento profissional | Ajustes, tabelas de furos, cotagem em série, ligações, autoria e pranchas | 14–22 | Conjunto de desenhos-piloto com normas e dados auditados. |
| F4 — conjuntos e eixos | Estrutura, BOM hierárquica, ocultação e eixos | 14–22 | Submontagens, vistas e ocultação preservam contagem e histórico. |
| F5 — projeto e documentação 3D | XREF/índice de projeto e vistas associativas 3D | 16–26 | Mudança externa e topológica têm atualização ou diagnóstico correto. |
| F6 — engenharia | Geradores adicionais e cálculos selecionados | 18–32 | Métodos acordados e benchmarks técnicos aprovados; FEA orçada separadamente. |
| F7 — fabricação ampliada | Chapas, planificação, listas de corte, nesting e interfaces de fabricação | 20–36 | Prova de processo com peças e dados de fabricação reais. |

**MVP F0–F2:** 21–33 pessoa-semanas; acrescentar reserva inicial de 25–35%, resultando em aproximadamente 26–45 pessoa-semanas. Uma equipe de três pessoas integralmente alocadas tem limite aritmético de 9–15 semanas com reserva; para planejamento realista, considerar **12–20 semanas de calendário**, sujeito aos bloqueios de F0 e à disponibilidade de revisão mecânica.

**Patamar profissional F0–F4:** 49–77 pessoa-semanas antes da reserva. F5–F7 são decisões de investimento posteriores. Não somar FEA, CAM completo ou certificação normativa como se estivessem cobertos por essas faixas.

### 11.1 Ordem de dependências

```text
F0: persistência + identidade + transações
  └─ F1: perfil → peças → BOM → lista/balões → auditoria
       └─ F2: conteúdo/furos + cotagem/símbolos → associatividade → MVP
            ├─ F3: detalhamento e conteúdo autoral
            └─ F4: estrutura → BOM hierárquica/ocultação → eixos
                 ├─ F5: projeto e documentação 3D
                 ├─ F6: geradores e cálculo
                 └─ F7: chapas e fabricação, após prova específica do kernel
```

Distribuição sugerida de responsabilidades: engenharia de domínio/CAD; engenharia de sessão/I/O; engenharia de UI/integração; revisor mecânico compartilhado. São frentes de trabalho propostas para o projeto, não agentes executados durante esta pesquisa.

A estrutura de F4 pode começar após F2; o gerador de eixos depende também da autoria de conteúdo MEC-019 de F3. Projeto e vistas 3D em F5 podem ser entregues separadamente, respeitando as dependências de MEC-025 e MEC-026. O diagrama resume os patamares; o backlog define as dependências por recurso.

### 11.2 Primeiras duas semanas sugeridas

| Ordem | Tarefa concreta | Evidência exigida |
|---|---|---|
| 1 | ADRs de identidade, perfil e persistência; inventário do codec fixado | Documentos curtos e lista de formatos/objetos realmente disponíveis. |
| 2 | Fixture autoral com duas peças, duas vistas da mesma peça, TABLE e balão | Contagem esperada independente da aparência. |
| 3 | Spike de XDATA/XRecord e handles, antes de UI completa | Salvar/reabrir/copy/undo automatizados; comparação do domínio. |
| 4 | Skeleton `ocs_mechanical`, camada e adaptadores mínimos | Compilação isolada e regras arquiteturais respeitadas. |
| 5 | Esboço da aba com os componentes iced existentes | Revisão de navegação e largura; ações reais apenas. |
| 6 | Primeiro fluxo `OCMPARTREF → OCMBOM → OCMPARTSLIST` | Demonstração reproduzível, sem dependência de catálogo externo. |

## 12. Validação e critérios de liberação

### 12.1 Pacote de desenhos de referência

| Fixture proposta | Problema coberto | Resultado esperado |
|---|---|---|
| Placa com furos e quatro fixadores | Semântica de peça e característica | Fixadores contam; furos não entram na BOM. |
| Mesma peça em frontal e lateral | Identidade da ocorrência | Uma ocorrência física; duas vistas. |
| Subconjunto repetido | Contagem por caminho | Quantidade de filhos multiplica pela de pais, sem duplicação por vista. |
| Chapas sobrepostas | Ocultação | Mover altera representação, sem destruir geometria-fonte. |
| Cotas e símbolos em layout | Escala e associações | Alterar viewport mantém valor físico e altura de papel conforme estilo. |
| Eixo escalonado | Gerador e dependências | Editar trecho atualiza vistas e sinaliza referências que perderam identidade. |
| Desenho em polegadas | Unidade e conteúdo | Conversão explícita e parâmetros físicos equivalentes. |
| Arquivo com objeto/proxy desconhecido | Interoperabilidade | Diagnóstico e preservação do original; nenhuma promessa de edição semântica. |
| Dois desenhos e tarefa atrasada | Isolamento | Resultado não é aplicado no documento ativo errado. |
| Biblioteca ausente ou atualizada | Reprodutibilidade | Objeto existente mantém versão e representação/receita incorporada. |

Fixtures comerciais devem ser autorizadas e versionadas com indicação de produtor e versão. Fixtures autorais não comprovam, sozinhas, interoperabilidade com ACM.

### 12.2 Camadas de verificação

1. **Domínio:** invariantes de contagem, IDs, ciclos, agrupamento, unidades e numeração. Usar testes gerativos quando houver combinatória relevante.
2. **Sessão:** histórico, cancelamento, cópia/cola, `WBLOCK`, unidades, blocos aninhados e remapeamento.
3. **I/O:** comparar significado após duas regravações e entre DWG/DXF aprovados; não comparar apenas hash de bytes ou imagem.
4. **Representação:** prévia, canvas, plotagem e PDF; conferir textos, símbolos, estilos e auxiliares.
5. **UI e fluxo:** botões, teclado, localização, seleção, painéis e retorno de erros; aproveitar harness atual.
6. **Compatibilidade externa:** abrir saídas no CAD-alvo e confrontar campos/quantidades com resultados de origem.
7. **Engenharia:** resultados de referência independentes, análise dimensional, tolerância numérica e revisão especializada para cálculos.

O manifesto raiz usa `autotests = false`: testes novos em `tests/` precisam de registro explícito `[[test]]`, ou devem ficar nos módulos/crates já descobertos. Não criar arquivos de teste que nunca serão executados.

Comandos de verificação **futuros**, após os módulos existirem:

```sh
cargo test --locked -p ocs_mechanical
cargo test --locked --lib mechanical
cargo test --workspace --locked
python3 scripts/arch_check.py report --markdown
```

Para a revisão, usar também `arch_check.py diff` contra a base da mudança conforme CI. Esses comandos não foram executados como validação de recursos inexistentes nesta entrega documental.

### 12.3 Metas de desempenho propostas

Metas para orientar benchmark, não resultados medidos. F0 deve fixar hardware, build release, massa de dados e método antes de adotá-las como gates.

| Operação | Massa de referência | Meta inicial desktop |
|---|---|---|
| Consulta de biblioteca indexada | 10.000 variantes de teste | p95 inferior a 200 ms após índice carregado. |
| BOM plana completa | 10.000 ocorrências | p95 inferior a 1 s, fora da thread da UI quando necessário. |
| Atualização de um fixador | Mesmo desenho | Processar dependentes locais; p95 inferior a 100 ms no caso simples. |
| Inserção com prévia | Peça simples da biblioteca mínima | Resposta de interação próxima de um quadro; p95 inferior a 33 ms. |
| Tarefa longa | Regeneração/ocultação grande | Progresso, cancelamento e ausência de aplicação de resultado obsoleto. |

No web, medir separadamente. Considerar que o worker existente é dedicado a parsing/serialização; cálculo mecânico em worker exige desenho próprio de mensagens e orçamento. Não supor disponibilidade de threads ou de solvers executáveis externos.

### 12.4 Gate do MVP

Liberar F2 somente com fluxo 5.3 aprovado, MEC-001–014 atendidos no escopo declarado, zero perda conhecida de IDs/quantidades em formatos C2 aprovados, histórico completo e erros acionáveis. Símbolos e tamanhos ainda não revisados não entram como conteúdo normalizado liberado.

## 13. Riscos, decisões e mitigação

| Risco | Impacto | Mitigação e responsável sugerido |
|---|---|---|
| Codec não preservar registros necessários | Alto; impede C2 | Spike em F0; correção pontual no codec ou redução explícita de formatos; responsável I/O. |
| Confundir vista com ocorrência ou contar referência duas vezes | Alto; BOM errada | Invariantes e fixtures antes de UI; responsável domínio. |
| Mudança topológica romper associações | Alto | Identidade de características, estado órfão e reassociação; domínio/kernel. |
| Normas e tabelas sem edição/origem verificáveis | Alto | Manifestos, aquisição autorizada e revisão mecânica; responsável conteúdo. |
| Expansão precoce para CAE/CAM completo | Alto no prazo | Encerrar MVP em F2 e aprovar investimento por patamar; responsável produto. |
| Regeneração travar interface ou aplicar resposta antiga | Alto | Índices reversos, cancelamento e revisão do documento; sessão/UI. |
| Escrita sobre arquivo ACM desconhecido | Alto | Contrato C0–C4, diagnóstico e exportação para cópia até retenção comprovada; I/O. |
| Duplicar motores de cotas, expressão ou tabela | Médio/alto | Adaptar DIM, TABLE e `ocs_expr`; revisão arquitetural. |
| Conteúdo proprietário incorporado indevidamente | Alto | Geometria, ícones e catálogos próprios/licenciados; inventário de origem e licença. |
| Diferenças desktop/web | Médio/alto | Testar ambos desde F0; solvers externos isolados como capacidade desktop opcional. |
| Registros mudarem fora do OpenCAD | Médio/alto | Detectar perda/divergência; preservar última representação e oferecer reparo explícito. |

### 13.1 Decisões recomendadas desde já

- Aba nativa, domínio `ocs_mechanical` e integração por sessão.
- Foco em um desenho no MVP, com IDs que permitam projeto futuro.
- ISO métrico inicial; ABNT tratada por mapeamento e revisão próprios.
- Identidade independente de vista, balão e número de item.
- Conteúdo autoral parametrizado, fixado por versão no desenho.
- Geometria comum com metadados próprios; compatibilidade ACM por tipo e versão comprovados.
- Cotagem, expressão, históricos e tabelas compartilhados com o núcleo atual.
- Ocultação derivada, sem fragmentar a geometria-fonte por padrão.

### 13.2 Decisões que F0 precisa fechar

1. Quais versões DWG e DXF preservam todos os registros mínimos no codec fixado?
2. Quais referências genéricas da sessão podem ser ampliadas sem duplicar DIMASSOC?
3. Onde persistir receitas incorporadas e como remapear handles e IDs nas cópias?
4. Qual subconjunto de normas, símbolos e tamanhos terá revisão disponível para F2?
5. Quais objetos de terceiros serão apenas visualizados e quais terão conversão explícita?
6. Qual desenho-piloto real representará a aceitação de produto e quem fará sua revisão mecânica?

São pontos de decisão da implementação, não impedimentos para usar este plano como backlog. A primeira ação recomendada é executar MEC-001 e consolidar os ADRs de identidade, persistência e associatividade.
