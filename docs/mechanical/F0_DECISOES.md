# F0 — decisões de fundação da Mecânica

Data: 09/12/2026, Brasília. Base Git: `feature/electrical`,
`05c350046a2d7cc4c7008f3814764430e078f48d`, com alterações locais compartilhadas.
Este registro documenta as escolhas da F0 técnica, concluída no escopo de MEC-001
registrado em [F0_VALIDACAO](F0_VALIDACAO.md). Aceite de produto, normas e F1 têm
suas próprias validações.

Referências: [plano §6–8, MEC-001, F0 e §13.2](PLANO_IMPLEMENTACAO_MECANICA.md),
[benchmark executável e evidências](F0_BENCHMARK.md) e
[relatório de persistência](F0_PERSISTENCIA.md). Formatos, fixtures e resultados
devem ser lidos na revisão indicada ali.
Os contratos de coordenação `/tmp/opencad-mechanical-f1/API.md` e
`/tmp/opencad-mechanical-f1/SESSION_API.md` são temporários: o código vinculado
abaixo é a referência verificável após a integração.

Estados usados: **decidido** é uma escolha de projeto; **implementado** exige código;
**validado** exige procedimento executado com escopo e revisão; **pendente** não
representa aceite. Um resultado do domínio não valida sessão, I/O, UI ou normas.

## 1. Identidade e fonte da contagem

**Decidido e implementado no domínio**, com validação específica de contagem no
benchmark: usar IDs tipados distintos de definição, ocorrência, vista, BOM, lista
e balão, locais ao documento. Um número de item não é identidade. Não existe nesta
F1 um identificador global de projeto ou garantia de unicidade entre arquivos.
Ver [DTOs](../../crates/ocs_mechanical/src/model.rs) e
[operações](../../crates/ocs_mechanical/src/document.rs).

- Definição guarda propriedades; ocorrência representa uma peça física; vista
  representa a mesma ocorrência graficamente. A BOM plana conta ocorrências
  válidas únicas e não multiplica filhos recursivamente nesta F1.
- Agrupamento usa `BomKey { code, revision, variant, material }`, com igualdade
  exata dos campos. Descrição não é chave. Esta escolha não é um catálogo normativo.
- Lista é um snapshot derivado da BOM. Balão vincula BOM e `occurrence_id`; editar
  propriedades pode dividir/fundir linhas sem fazer do texto do balão uma identidade.
- Números fixados são persistidos; colisões/zero/overflow devem retornar erro sem
  mutação. Consulta falível `try_bom()` propaga falha; não usar uma BOM vazia
  ou números zero para ocultar corrupção. O benchmark executou o caminho válido
  após essa correção; conferir os testes de corrupção da revisão integrada antes
  do aceite, pois eles não fazem parte desta medição.

**Evidência executada deste worker:** dataset com 1.000 definições, 10.000 ocorrências
e 20.000 vistas; 1.000 linhas e quantidade total 10.000 verificadas independentemente
de cada resultado cronometrado. O [benchmark](F0_BENCHMARK.md) registra os hashes da
revisão executada. Não testa edição por comando, balões, persistência ou histórico.

## 2. Persistência: dicionário autoritativo e markers

**Decidido e implementado; persistência validada nas 13 combinações C2 selecionadas.**
O [relatório final I/O](F0_PERSISTENCIA.md) identifica as versões, a baseline
estável de 18:03:43–18:03:57 (Brasília) e a regressão de DWG R14 legado sem
registro próprio, que fica fora dessa aprovação. O resultado integrado e os
limites constam de [F0_VALIDACAO](F0_VALIDACAO.md).
A escolha concreta é `NOD / OCS_MECHANICAL / STATE`, um XRecord contendo JSON
versionado em entradas String de código 1. Isso substitui a proposta inicial de
XDATA como identificador principal; XDATA não é requisito de identidade da F1.
Ver [storage.rs](../../crates/ocs_session/src/mechanical/storage.rs).

O storage inspecionado limita o payload a 4 MiB, divide texto em chunks UTF-8 de
até 200 bytes e valida schema/estado antes de sobrescrever. Schema desconhecido é
preservado como payload opaco e bloqueia edição semântica. Tamanho, corrupção,
chaves duplicadas e versão desconhecida precisam de testes próprios; inspeção não
comprova retenção pelo codec.

**Markers implementados na sessão**, validados no recorte de I/O descrito no relatório: XRecord
`OCS_MECHANICAL` no extension dictionary de cada entidade, entrada código 1 String
para papel (`occurrence`, `view`, `parts_list`, `balloon`, `balloon_component`) e
código 160 Int64 para ID e código 2 String com handle próprio para detectar cópia
genérica. O TEXT do balão inclui inventário CAD tipado 340 → Circle e 341 → Leader;
o Leader referencia o TEXT em `annotation_handle`. São índices de diagnóstico, subordinados ao STATE, nunca
uma segunda fonte de quantidades. A auditoria deve detectar divergência entre
marker copiado e vínculo autoritativo como `MEC_UNSUPPORTED_COPY`.

Não inferir ocorrência nova por marker, proximidade ou geometria semelhante. Quando
um registro se perde, preservar representação e expor diagnóstico/reparo explícito.
O [relatório F0 de persistência](F0_PERSISTENCIA.md) concentra a matriz de versões,
fixtures autorais e provas de duas gravações/reaberturas. Resultado parcial apenas
com LINE e STATE, mesmo em DWG/DXF, não comprova TABLE, balão ou MEC-001 inteiro.

## 3. Associatividade sem duplicar DIMASSOC

**Decidido; adaptação mecânica completa pendente.** Reusar cotas e seu vínculo CAD
existente: [Session::dimension_association](../../crates/ocs_session/src/dimension_assoc.rs),
`document::objects::AssociativeData::DimensionAssociation` e a geometria existente
em [dimension](../../crates/ocs_model/src/entities/dimension/). Não criar outro
motor de cotas, expressão ou tabela no domínio mecânico.

Os vínculos próprios da Mecânica são ocorrência → entidades/vistas, BOM → lista e
ocorrência/BOM → balão. Permanecem em DTOs com handles opacos; a sessão converte para
o CAD. Um futuro `FeatureReference` acrescentará identidade de característica e
caminho sem substituir a associação nativa da cota. A F1 atual não implementa um
grafo genérico incremental de características nem resolve identidade topológica.

O índice reverso e a regeneração previstos no plano são reconstruíveis a partir
do documento; não são cache global autoritativo. Associação ambígua deve virar
órfã e manter a última representação, com reassociação explícita. Snapshot do host
de entidades **e estrutura do Document** deve anteceder a mutação; alterações de
CAD e domínio pertencem à mesma operação de desfazer. O benchmark não valida essa
atomicidade: ela pertence às provas de sessão/histórico de MEC-001.

## 4. Remapeamento e receitas incorporadas

**Adaptador implementado e 27 testes aprovados às 17:50 (Brasília), incluindo a prova composta.**
As APIs `copy_occurrence` e `copy_occurrence_between` em
[copy.rs](../../crates/ocs_session/src/mechanical/copy.rs) cobrem ocorrência folha
independente, model space, coordenadas CAD em milímetros e translação. A prova
composta de cópia, histórico e duas reaberturas de cada formato AC1032 passou; esse resultado
não aprova outros tipos geométricos ou caminhos genéricos. Testes e protocolo real
de replay: [mechanical_f0_history_copy.rs](../../crates/ocs_session/tests/mechanical_f0_history_copy.rs).
Reusar o mapa de handles do núcleo de cópia, sem deduzir IDs mecânicos dele:
[clipboard/kernel.rs](../../crates/ocs_session/src/clipboard/kernel.rs) e
[copy_entities.rs](../../crates/ocs_session/src/copy_entities.rs).
`remap_object` trata referências XRecord tipadas como `Handle`; números embutidos
em strings JSON do STATE não são remapeados por esse mecanismo genérico.

| Operação | Contrato necessário para declarar suporte semântico |
| --- | --- |
| Copiar ocorrência no desenho | ID de ocorrência novo; definição compartilhada; handles mapeados; quantidade aumenta uma vez. |
| Acrescentar vista | ID de vista novo, mesma ocorrência; quantidade não muda. |
| Colar entre documentos | Remapear definição/ocorrência/vista/lista/balão/BOM e referências CAD; preservar vínculos internos; conflito por conteúdo/procedência, sem fusão só por nome. |
| COPY/PASTE genérico sem adaptador | Diagnosticar marker divergente; não promover em ocorrência física silenciosamente. |
| WBLOCK/INSERT/ARRAY/XREF | Aprovar operação por operação com fixture; ausência de teste não equivale a suporte. |

Definição entre documentos é reutilizada somente se todos os campos atuais de
`PartProperties` forem iguais. A numeração/fixação da BOM de origem não é importada:
a BOM do destino controla seus números. IDs locais e handles novos usam mapas
explícitos, incluindo inventário 340/341 e contribuintes das linhas TABLE.
Unidades incompatíveis ou indefinidas são recusadas; só um destino completamente
vazio/default pode adotar o perfil métrico padrão da origem no staging.
Campos JSON desconhecidos no schema 1 e entradas de marker desconhecidas bloqueiam
a cópia sem sobrescrever dados. Não há reparo ou conversão silenciosa.

Receitas futuras devem estar no payload próprio versionado, junto dos parâmetros,
hash/origem e subconjunto necessário à regeneração. **Planejado:** o schema F1
inspecionado contém peças, vistas, perfil, BOM e anotações básicas, sem DTO de
receita de catálogo. Não alegar incorporação/regeneração implementada. Mudança de
schema exige migração explícita; não introduzir catálogo grande em marker/XDATA.

## 5. Conteúdo, perfis e símbolos mínimos

**Decidido:** reservar `assets/mechanical/` para pacotes autorais, perfis e manifestos;
`assets/icons/mechanical/` contém ícones da interface e não é a biblioteca de peças.
O diretório de conteúdo ainda não existe nesta revisão. Criação, empacotamento e
carregamento desktop/web são pendentes de F2; o domínio puro não lê filesystem.

Manifesto proposto por pacote: ID estável, versão, licença, autoria/origem, unidades,
família, revisão normativa quando efetivamente revisada, parâmetros, tamanhos,
receitas e hashes. Objetos existentes devem fixar a versão utilizada; atualizar o
catálogo instalado não altera desenhos. Revisão e direito de redistribuição ainda
precisam de aprovação para cada conteúdo futuro.

**Implementado como default autoral:** `MechanicalProfile::metric()` identifica
`OCS_METRIC`, revisão `1`, milímetros, papéis de camadas e dimensões de anotação.
Isso não é perfil ISO/ABNT certificado. Conversão de unidade no domínio não implica
perfil em polegadas implementado na sessão; a superfície F1 oferece só o métrico.

**Subconjunto proposto para revisão F2**, retomando §9.4 do plano: quadro GD&T
simples, identificador de datum, rugosidade, solda básica e nota. Campos estruturados
e representação deverão ser revisados em conjunto. Nenhuma família de símbolo,
revisão de norma, tabela dimensional ou faixa de tamanho está liberada por este
documento. Fontes autorizadas, edição aplicável, especialista e registro de revisão
continuam **pendentes**; o escopo pode ser reduzido pelo revisor mecânico. Não foram
consultadas fontes externas nem adicionadas alegações normativas nesta entrega.

## 6. Compatibilidade C0–C4 e objetos de terceiros

Os níveis continuam os do [plano §8.2](PLANO_IMPLEMENTACAO_MECANICA.md).

| Nível | Decisão e evidência mínima | Estado desta entrega |
| --- | --- | --- |
| C0, visual | Geometria comum/proxy disponível, com fixture aberta e diagnóstico conhecido. | Não executado por este worker; não declarar suporte a objeto mecânico externo por inspeção. |
| C1, geometria | Edição/exportação explícita de entidades comuns com relatório de perdas. | Não executado por este worker. |
| C2, semântica OpenCAD | Duas gravações/reaberturas por versão DWG/DXF, equivalência de IDs/quantidades/vínculos; cópia e histórico conforme MEC-001. | Matriz e resultados na frente [persistência](F0_PERSISTENCIA.md); nenhum formato aprovado apenas por este ADR ou benchmark. |
| C3, semântica ACM | Tipo e versão determinados, fixture autorizada e comparação no aplicativo de origem. | Fora da F1; conversão semântica externa não implementada. |
| C4, engenharia | Contrato separado por formato/conteúdo, entrada e saída verificadas. | Fora deste F0; existência de STEP geométrico não comprova BOM ou PMI. |

Objetos de terceiros desconhecidos permanecem opacos/visuais quando possível.
Conversão exige ação explícita, procedência, diagnóstico e cópia de saída até provar
retenção. Não prometer edição inteligente, migração `AM*` ou sobrescrita sem perda.
Não houve execução de CAD externo nesta entrega.

## 7. Piloto autoral e critério revisável de aceite

**Proposto, ainda sem aceite humano:** prancha autoral de placa com quatro fixadores,
duas vistas da mesma placa física, referência de peças, lista TABLE e balões.
Cinco ocorrências físicas: placa ×1 e fixador ×4; vistas e balões adicionais não
alteram quantidades. Dimensões/representações são de teste, sem finalidade de
dimensionamento ou alegação normativa. A fixture mínima técnica do spike pode ser
menor; o piloto não está aceito só porque a fixture passa.

Já existem o [gerador da fixture técnica](fixtures/f0/fixture.rs), seu
[manifesto de resultados esperados](fixtures/f0/expected.json),
[procedimento](fixtures/f0/README.md) e [consumidor real de I/O](fixtures/f0/run_real_io.py).
Essa fixture menor contém placa ×1, pinos ×2 e uma vista adicional, totalizando
três ocorrências físicas; não é a prancha-piloto de cinco ocorrências proposta
acima. A presença dos arquivos não comprova execução: resultados e formatos devem
constar do [relatório de persistência](F0_PERSISTENCIA.md). Critério de revisão do piloto:

1. Registrar versão do piloto, autor, revisor, data, aplicação/codec e formatos.
2. Conferir IDs, linhas, quantidades e vínculos contra resultado esperado escrito;
   segunda vista/segundo balão não contam e remover balão não remove ocorrência.
3. Editar código/material, atualizar TABLE/balões e renumerar com número fixado;
   desfazer/refazer deve restaurar geometria, metadados e indicador de alteração.
4. Salvar/reabrir duas vezes em cada formato candidato e comparar significado,
   posição/estilo de lista, Unicode e referências; preservar log e diagnóstico.
5. Exercitar cópia de ocorrência, vista e colagem entre documentos, ou marcar cada
   operação sem suporte com diagnóstico; nunca inventar quantidade.
6. Revisar aparência no canvas/plotagem e declarar quais símbolos foram avaliados.

**Pendentes:** o usuário/produto ainda precisa designar revisor mecânico, confirmar
que o piloto representa seu uso real e aceitar/ajustar critérios. Sem nomeação e
registro de revisão não há aceite de produto nem de conteúdo normativo. Alterações
de critério devem preservar versão anterior e justificativa.

## 8. Fechamento das perguntas de §13.2

| Pergunta | Resposta e pendência |
| --- | --- |
| Versões DWG/DXF aprovadas | 13 combinações C2: DWG AC1015–AC1032 nas seis versões enumeradas e DXF texto AC1014–AC1032 nas sete versões enumeradas em [F0_PERSISTENCIA](F0_PERSISTENCIA.md); DWG R14 legado sem registro próprio excluído. |
| Referências genéricas sem duplicar DIMASSOC | Reusar associação de cotas existente; links mecânicos no domínio/sessão; grafo genérico futuro ainda não implementado. |
| Receitas e remapeamento | STATE versionado para receita futura; handles tipados no núcleo, IDs JSON no adaptador. Cópia de folha/model space/mm/translação validada, incluindo inventário e reabertura AC1032; receitas, assemblies e outros transforms permanecem futuros. |
| Normas/símbolos/tamanhos F2 | Default métrico autoral; cinco famílias propostas; revisão, tamanhos e liberação humana pendentes. |
| Objetos externos visualizados/convertidos | C0/C1 apenas por evidência específica; nenhum tipo ACM convertido na F1; C3/C4 separados. |
| Piloto e revisor | Piloto autoral proposto acima; escolha de uso real, responsável e aceite humano pendentes. |

Compilação e baseline de desempenho estão em [F0_BENCHMARK](F0_BENCHMARK.md).
A revisão integrada das provas MEC-001 encerrou a **F0 técnica no escopo declarado**.
As pendências de produto, piloto real e conteúdo normativo continuam nas fases
correspondentes; não são convertidas em funcionalidades aprovadas por esse aceite.

Conferência integrada final: **09/12/2026**, após a baseline de
**18:03:43–18:03:57 (Brasília)**. Prova composta: 27/27; I/O nativo: 19/19;
consumidor real: 3/3; zero filtros/ignorados nas execuções finais. O I/O conservou
24 hashes antes/depois. A suíte padrão separa a regressão de DWG R14 legado,
sem skip; não infere milímetros. A nova preservação R14 com registro próprio é
uma entrega separada, não promovida automaticamente à seleção desta F0.
Logs, fontes, artefatos e manifestos ficam na nota 53 do Obsidian e em
[F0_VALIDACAO](F0_VALIDACAO.md). Visualização, plotagem, CAD externo e conteúdo
normativo mantêm seus próprios limites e não são aprovados por esta fundação.
