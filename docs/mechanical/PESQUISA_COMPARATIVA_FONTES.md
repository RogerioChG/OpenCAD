# Pesquisa pública — CAD mecânico e detalhamento de fabricação

**Consulta:** 09/12/2026. **Documento associado:** [plano de implementação](PLANO_IMPLEMENTACAO_MECANICA.md).

## 1. Como interpretar a pesquisa

Este caderno registra uma síntese funcional própria, acompanhada das fontes públicas consultadas. Não reproduz manuais nem distribui bibliotecas de fabricantes. Cada referência indica a versão encontrada; não presumir que uma página antiga descreve todos os detalhes da versão atual.

Classificação de evidência:

- **Direta:** o conteúdo pertinente da página pública foi retornado e examinado.
- **Indexada:** foram examinados trechos públicos indexados; o portal não entregou o corpo completo nessa consulta.
- **Fabricante/comercial:** informação publicada pelo fabricante, útil para escopo e comparação; não representa ensaio independente de comportamento, qualidade ou desempenho.
- **Proposta:** conclusão ou decisão de arquitetura do plano, sem pretensão de ser descrição do concorrente.

Páginas dinâmicas, PDFs indexados e documentação no ramo `main` podem mudar. Esta entrega registra URLs e versões declaradas, sem produzir um espelho de toda a documentação pública. Não houve execução de AutoCAD Mechanical, BricsCAD, DraftSight, ZWCAD ou FreeCAD para validar interoperabilidade.

## 2. Mapa de cobertura funcional

| Família examinada | AutoCAD Mechanical | Comparação complementar | Aplicação no plano |
|---|---|---|---|
| Configuração, normas e propriedades | A01, A03, A04 | B01, Z02 | MEC-003 |
| Desenho, edição e linhas auxiliares | A02 | B01, Z02 | MEC-002/011/017 |
| Biblioteca, variantes, vistas e autoria | A05–A07 | B04, Z01 | MEC-009/019 |
| Referências, listas e balões | A08, A09 | B02/B03, D01/D02 | MEC-004–007 |
| Estrutura de conjuntos e referências externas | A10, A11 | B05, Z01, F02 | MEC-021/022/025 |
| Ocultação de linhas em 2D | A12 | A10, B01 | MEC-023 |
| Cotagem de fabricação e ajustes | A13, A14 | D04, Z02 | MEC-011/015/017 |
| GD&T, datums, rugosidade, solda e arestas | A15–A18, A24/A25, A29 | B01, D04 | MEC-012/013 |
| Tabelas de furos | A19 | Z01: gerador de furos, escopo diferente | MEC-010/016 |
| Pranchas, detalhes e revisões | A20, A02 | D03, F01 | MEC-020/026 |
| Eixos, molas, cames | A21/A22/A28 | Z01/Z02 | MEC-024/027 |
| Rolamentos, juntas aparafusadas, propriedades e FEA | A23/A26/A27/A30 | F03, Z02 | MEC-028/029 |
| Novidades e manutenção de revisões | A24/A25/A31/A32 | D04, Z01 | Perfis versionados e regressões |
| Chapas, dobras, planificação e exportação | Expansão além do foco 2D principal | B06–B08 | MEC-030 |
| Documentação de sólidos e montagem 3D | Distinta da estrutura 2D | F01/F02 | MEC-025/026 e expansão |

A cobertura de uma família significa análise dos tópicos identificados. Não significa implementação integral do produto, acesso ao texto completo das normas nem leitura de todas as páginas relacionadas.

## 3. AutoCAD Mechanical — fontes principais

### A01

[About Configuring AutoCAD Mechanical Toolset — Help 2027](https://help.autodesk.com/cloudhelp/2027/ENU/AutoCAD-Mechanical/files/GUID-C1B51940-A19D-4566-82F4-982E31819B44.htm). **Evidência: direta.**

O guia organiza configuração por modelos de desenho, padrão ativo, símbolos, cotagem, folhas, conteúdo e estrutura. Distingue preferências de instalação das configurações gravadas com o desenho.

**Conclusão:** preparar perfis e modelos antes de proliferar comandos especializados; guardar no desenho tudo que afeta sua interpretação.

### A02

[AutoCAD / AutoCAD Mechanical Toolset Command Maps — Help 2026](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-Mechanical/files/GUID-1354621C-1BE8-4C79-882D-2FC14F27108A.htm). **Evidência: direta.**

Mapa funcional para geometria, reutilização, modificação, folhas e anotação. Serve como índice de vocabulário e agrupamento de ferramentas, incluindo famílias `AM*` utilizadas no plano.

**Conclusão:** mapear tarefas para recursos próprios, compartilhando comandos genéricos já existentes; usar nomes de migração apenas quando o comportamento tiver especificação e testes.

### A03

[About Selecting a Drafting Standard — Help 2027](https://help.autodesk.com/cloudhelp/2027/ENU/AutoCAD-Mechanical/files/GUID-91A27BD0-3D48-49F1-B8D7-F6E10CA6D163.htm). **Evidência: indexada.**

O padrão controla estilos e formatos de objetos mecânicos, cotas e tabelas. O tópico informa que trocar o padrão não altera automaticamente todos os objetos já criados.

**Conclusão:** separar perfil para novas entidades da migração explícita de objetos existentes.

### A04

[FAQ: What is Automatic Property Management? — Help 2027](https://help.autodesk.com/cloudhelp/2027/ENU/AutoCAD-Mechanical/files/GUID-3FD426A5-A372-40A0-BB2B-EBA04AC90BFF.htm). **Evidência: direta.**

O comportamento dos comandos considera o papel dos objetos e suas propriedades, incluindo camada, estilo de linha e elegibilidade para ocultação.

**Conclusão:** criar um serviço de política de objetos por papel mecânico. Auxiliares e contornos devem ter significados distintos, mesmo quando o usuário renomear camadas.

### A05

[About Configuring Standard Part Content Libraries — Help 2027](https://help.autodesk.com/cloudhelp/2027/ENU/AutoCAD-Mechanical/files/GUID-2DE439A7-DD13-4E19-A4B9-C3383C4A5B19.htm). **Evidência: direta.**

A configuração de conteúdo inclui padrões disponíveis, ordem de apresentação, camadas próprias e representação. Algumas preferências são locais à instalação.

**Conclusão:** distinguir catálogo instalado, preferências de busca e dados incorporados ao desenho. A representação existente deve sobreviver à ausência da biblioteca original.

### A06

[About Content Libraries — Help 2025](https://help.autodesk.com/cloudhelp/2025/ENU/AutoCAD-Mechanical/files/GUID-D80CCFCC-BD45-4C2B-9090-2864C5C3055C.htm). **Evidência: direta.**

Descreve pesquisa de conteúdo, escolha de tamanho/vista e geração de vistas adicionais com `AMPOWERVIEW`. Inclui criação e personalização de bibliotecas.

**Conclusão:** tratar família, variante e vista como conceitos separados no catálogo próprio.

### A07

[About Authoring Content — Help 2027](https://help.autodesk.com/cloudhelp/2027/ENU/AutoCAD-Mechanical/files/GUID-8C626BA2-5446-46C8-B78C-7606A6FA06F6.htm). **Evidência: direta.**

Conteúdo personalizado pode variar de geometria simples a peça com tamanhos válidos, vistas, atualização de BOM e comportamento mecânico. O tópico também exemplifica limitações da biblioteca fornecida.

**Conclusão:** autoria é um recurso próprio do produto; não confundir um bloco estático com uma peça parametrizada que participa de listas e relações.

### A08

[About Creating BOMs — Help 2026](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-Mechanical/files/GUID-332A2D3E-A4EB-4181-8270-1A89BBAD691E.htm). **Evidência: direta.**

A BOM reúne informações de peças; listas e balões a utilizam. Há escopos de desenho, borda e conjunto; inserções posteriores podem atualizar os dados automaticamente.

**Conclusão:** BOM como modelo derivado com escopo explícito, distinto de sua apresentação em uma TABLE.

### A09

[About the Part Reference Workflow — Help 2026](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-Mechanical/files/GUID-B7EA65F7-B383-487F-BA2E-07EFA381D42D.htm). **Evidência: direta.**

Referências identificam geometria como peças, fornecem propriedades à BOM e permitem relacionar balões à peça.

**Conclusão:** permitir adicionar semântica a desenhos existentes, sem exigir a reconstrução de todo o documento como montagem estruturada.

### A10

[About Mechanical Structure — Help 2023](https://help.autodesk.com/cloudhelp/2023/ENU/AutoCAD-Mechanical/files/GUID-EB5DAA3C-D0C6-42BD-83B4-C2BD731B7C6B.htm). **Evidência: direta.**

Estrutura organiza vistas sob peças e conjuntos e inclui referências, agrupamentos e relações de representação. O tópico alerta sobre mistura de referências de peças e estrutura, que pode confundir a BOM.

**Conclusão:** separar definição, ocorrência e vista; impedir dupla contagem na conversão de fluxos. A hierarquia 2D não deve ser apresentada como solucionador de montagem 3D.

### A11

[About Xrefs for Mechanical Structure — Help 2026](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-Mechanical/files/GUID-2D8FA2E2-5281-4412-AD16-C14B66F12780.htm). **Evidência: indexada.**

Referências mecânicas externas podem reutilizar componentes específicos e refletir mudanças da origem, diferenciando-se da referência genérica ao desenho inteiro.

**Conclusão:** projeto futuro precisa identificar documentos, componentes e revisões, além do caminho do arquivo.

### A12

[About Creating and Modifying AM2DHIDE Hide Situations — Help 2023](https://help.autodesk.com/cloudhelp/2023/ENU/AutoCAD-Mechanical/files/GUID-60FFD8FD-714B-40F4-8D00-FA62D0A8458A.htm). **Evidência: indexada.**

O fluxo descrito pode quebrar objetos de fundo e mover segmentos para camadas de representação oculta. O comportamento precisa ser distinguido da ocultação associativa da estrutura.

Complemento: [How to turn off or remove hidden lines behind content in AutoCAD Mechanical — Autodesk Support](https://www.autodesk.com/support/technical/article/caas/sfdcarticles/sfdcarticles/How-to-turn-off-or-remove-hidden-lines-behind-content-in-AutoCAD-Mechanical.html), artigo de 10/12/2025, **evidência indexada**.

**Conclusão:** preservar geometria original por padrão e modelar oclusão como relação; oferecer conversão em geometria apenas como ação explícita.

### A13

[About Power Dimensions — Help 2026](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-Mechanical/files/GUID-27CCF425-3FAF-4732-B040-2A0912306DD3.htm). **Evidência: direta.**

Reconhecimento do tipo de cota, séries, organização e incorporação de ajustes/tolerâncias compõem um fluxo voltado à fabricação, com tratamento de escala e edição contextual.

**Conclusão:** estender os comandos DIM existentes por políticas e metadados; preservar a associação e a medição já implementadas.

### A14

[About Adding Fits and Tolerances to Dimensions — Help 2026](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-Mechanical/files/GUID-55003B84-AE55-403C-B99D-D39E853275C6.htm). **Evidência: direta.**

Apresentação, precisão, desvios e designações de ajustes são configuráveis; listas de ajustes derivam das cotas e de seu escopo.

**Conclusão:** armazenar nominal, desvio e designação de forma estruturada. Tabela de ajustes deve acompanhar as cotas, com origem dos dados normativos identificada.

### A15

[About Creating Feature Control Frame Symbols — Help 2026](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-Mechanical/files/GUID-80AE363E-07E9-4808-A7E9-5C22D77A1B0B.htm). **Evidência: direta.**

Quadros GD&T contêm características, valores e referências a datums, podendo ter múltiplos quadros e anexações específicas. Recursos variam com padrão e revisão.

**Conclusão:** manter modelo estruturado e regras por revisão, ampliando o editor de tolerância existente no OpenCADStudio.

### A16

[About Surface Texture Symbols — Help 2026](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-Mechanical/files/GUID-0FDD34A8-C6FB-485C-BEEB-0CEE5752586B.htm). **Evidência: direta.**

Documenta símbolos livres/anexados, requisitos de superfície, reutilização e diferenças entre revisões, incluindo ISO 21920-1:2021 e ISO 1302:2002.

**Conclusão:** revisão normativa e requisitos persistentes; estilo visual sozinho não basta para interpretar rugosidade.

### A17

[About General Welding Symbols — Help 2026](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-Mechanical/files/GUID-F932CFCF-BFAC-4C13-B399-2B22E1A8718C.htm). **Evidência: direta.**

Símbolos de solda contemplam lados distintos, dados adicionais, múltiplas setas e indicação de campo/contorno. A página lista ISO 2553:2019 e outras revisões/normas.

**Conclusão:** separar dados do lado da seta e do lado oposto; suportar apenas combinações válidas no perfil escolhido.

### A18

[About Symbols — Help 2026](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-Mechanical/files/GUID-9A9C712D-9784-4836-96A5-FE9943CD759E.htm). **Evidência: direta.**

Índice de onze famílias de símbolos, comportamento de anexação, edição e biblioteca. Associações perdidas são identificadas pelo monitor de anotações.

**Conclusão:** construir infraestrutura comum de anexação e diagnóstico para todos os símbolos; disponibilizar famílias gradualmente.

### A19

[About Hole Charts — Help 2023](https://help.autodesk.com/cloudhelp/2023/ENU/AutoCAD-Mechanical/files/GUID-4EC35A89-9F4B-4F3D-9E03-00AA251D87BA.htm). **Evidência: direta.**

Tabela relaciona posição, dimensão e etiquetas dos furos selecionados. Alterações e exclusões podem atualizar os dados; furos novos exigem inclusão explícita no fluxo descrito. Há tabelas agrupadas e múltiplas origens.

**Conclusão:** persistir origem, conjunto de membros e política de etiquetas; não prometer descoberta automática de qualquer furo novo.

### A20

[About Detail Views — Help 2022](https://help.autodesk.com/cloudhelp/2022/ENU/AutoCAD-Mechanical/files/GUID-D01F3B57-72B0-4AB7-8B7C-0DB970CF2F06.htm). **Evidência: indexada.**

Detalhes ampliam regiões e possuem comportamentos diferentes conforme estrutura, model space ou layout. A associação e a escala afetam a atualização e a cotagem.

**Conclusão:** um detalhe deve identificar fonte, escala e modo de atualização. Evitar produzir cópias sem procedência que pareçam associativas.

### A21

[About the Shaft Generator — Help 2025](https://help.autodesk.com/cloudhelp/2025/ENU/AutoCAD-Mechanical/files/GUID-4333EC6F-B3B9-4D0C-B6D1-63295AD095ED.htm). **Evidência: direta.**

Gerador define trechos e detalhes de eixos, admite peças relacionadas e atualiza suas representações entre vistas.

**Conclusão:** eixo como receita ordenada de seções e características, com geometria derivada e editor próprio.

### A22

[About Spring Calculations — Help 2025](https://help.autodesk.com/cloudhelp/2025/ENU/AutoCAD-Mechanical/files/GUID-496B187B-DEA1-4901-AA7B-6A53BF9CBF1A.htm). **Evidência: direta.**

O fluxo diferencia catálogos, projeto modificado e desenho sem cálculo. Parâmetros e verificações dependem do tipo de mola e da referência adotada.

**Conclusão:** liberar gerador geométrico e dimensionamento em entregas separadas; ambos precisam de procedência e versões.

### A23

[About Bearing Calculations — Help 2026](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-Mechanical/files/GUID-9F1740EA-2F28-474B-A165-79622B7A7206.htm). **Evidência: direta.**

Documenta cálculos estáticos e dinâmicos com entradas e restrições próprias e sua relação com inserção de rolamentos.

**Conclusão:** forma geométrica, catálogo de capacidade e método de cálculo são dados distintos. A biblioteca não pode fornecer resultados de engenharia apenas a partir de dimensões.

### A24

[Revision Updates to ANSI Standard Symbols — novidades 2027](https://help.autodesk.com/cloudhelp/2027/ENU/AutoCAD-Mechanical-WhatsNew/files/GUID-CF2483BE-B531-4F50-849A-08110EA993C9.htm). **Evidência: direta.**

Inclui ASME Y14.5–2018 R(2024) para quadros e datums, mantém revisões legadas e documenta conversão para bloco em determinados salvamentos para formatos antigos.

**Conclusão:** revisão do símbolo e versão do formato são eixos de compatibilidade diferentes; conversões precisam informar a redução de capacidade.

### A25

[Revision Updates to ISO Standard Symbols — novidades 2027](https://help.autodesk.com/cloudhelp/2027/ENU/AutoCAD-Mechanical-WhatsNew/files/GUID-B3838B80-1828-45B1-851E-97DD735718A4.htm). **Evidência: direta.**

Introduz suporte a ISO 13715:2017 para arestas, preserva revisões anteriores e descreve conversão em bloco em formatos antigos.

**Conclusão:** guardar revisão no objeto e exigir migração deliberada. Não transformar a abertura de um arquivo antigo em atualização normativa automática.

### A26

[FEA 2D — Calculation Dialog Box — Help 2026](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-Mechanical/files/GUID-1F01F143-F30C-4243-8FBB-379657332B6A.htm). **Evidência: direta.**

O fluxo inclui material, espessura, condições de contorno, cargas, malha e resultados. A configuração explicita hipóteses do problema 2D.

**Conclusão:** FEA requer módulo e validação próprios; não é consequência automática do solver de restrições geométricas disponível no OpenCADStudio.

### A27

[About Screw Calculations — Help 2023](https://help.autodesk.com/cloudhelp/2023/ENU/AutoCAD-Mechanical/files/GUID-04EB567B-58C1-4A21-957D-E1694BB91643.htm). **Evidência: indexada.**

Cálculo de ligação aparafusada considera componentes, cargas e hipóteses específicas. Há limites e simplificações declarados no método.

**Conclusão:** separar assistente geométrico de fixação de verificação estrutural da junta. Relatórios devem apresentar o método e seu domínio de validade.

### A28

[About Cam Plates and Cylinders — Help 2025](https://help.autodesk.com/cloudhelp/2025/ENU/AutoCAD-Mechanical/files/GUID-4A3C2396-EEB7-4841-9148-8AF74C743B97.htm). **Evidência: indexada.**

Cames são associados a diagramas de movimento e a condições entre trechos, com análise de movimento.

**Conclusão:** planejar um gerador com especificação cinemática própria, após eixos e infraestrutura de conteúdo, sem reduzir o recurso a uma curva desenhada.

### A29

[AMDATUMTGT — Command — Help 2018](https://help.autodesk.com/cloudhelp/2018/ENU/AutoCAD-Mechanical/files/GUID-6BF210A6-EEFF-4AE3-830C-B3C134915043.htm). **Evidência: indexada; referência histórica de vocabulário.**

Confirma o nome do comando de alvo de datum e o fluxo de anexação/posicionamento. Limites de campos dessa versão não foram adotados como requisitos atuais.

**Conclusão:** a tabela de comandos do plano pode referenciar o nome conhecido, mas a especificação do recurso deve usar a revisão normativa escolhida para o OpenCAD.

### A30

[AMINERTIA — Command — Help 2016](https://help.autodesk.com/cloudhelp/2016/ENU/AutoCAD-Mechanical/files/GUID-89D06668-A9CE-46D7-998B-AF61E00D1D5D.htm). **Evidência: indexada; referência histórica de família funcional.**

Documenta propriedades geométricas de uma seção fechada e inserção de resultados.

**Conclusão:** propriedades de seção formam uma primeira entrega de cálculo mais delimitada que FEA. Fórmulas e validação da implementação exigem referências técnicas adicionais.

### A31

[What's New in AutoCAD Mechanical 2027 Toolset](https://help.autodesk.com/cloudhelp/2027/ENU/AutoCAD-Mechanical-WhatsNew/files/GUID-186368C4-E4EC-499C-8F3A-315AD4892C6C.htm). **Evidência: direta.**

Além de revisões de símbolos, a página registra correções em contagem após UNDO, listas, bibliotecas e salvamento para versões anteriores.

**Conclusão:** histórico e round-trip são critérios centrais do produto, não acabamento opcional posterior à interface.

### A32

[What's New in AutoCAD Mechanical 2026 Toolset](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-Mechanical-WhatsNew/files/GUID-7258AC18-B4D4-4B03-A61C-6C68893FA0EA.htm). **Evidência: indexada.**

Inclui atualizações de símbolos ISO, biblioteca e correções em tabelas, listas e representação.

**Conclusão:** manter matrizes de revisão e regressões por família. A documentação de novidades complementa, mas não substitui, a especificação funcional dos tópicos de Help.

## 4. BricsCAD Mechanical

### B01

[Overview of 2D Mechanical Drawings Commands — V27](https://help.bricsys.com/en-us/document/bricscad-mechanical/2d-mechanical-drawings/overview-of-2d-mechanical-drawings-commands?version=V27). **Evidência: direta.**

Lista comandos de cotagem e símbolos segundo padrões, configurações do ambiente 2D e edição contextual. A página consultada declara compatibilidade de desenhos AutoCAD Mechanical entre 2012 e 2022 e trata versões fora desse intervalo com restrições.

**Conclusão:** suporte mecânico precisa de contrato por versão e tipo de objeto. Não converter a alegação genérica de “DWG compatível” em promessa de edição semântica irrestrita.

### B02

[Bill of Materials Manager](https://help.bricsys.com/en-us/document/bricscad-mechanical/assembly-design/bill-of-materials-manager). **Evidência: direta.**

Gerenciador permite configurar BOMs, reutilizar modelos e trabalhar com escopos e apresentações distintos. O fluxo não depende exclusivamente da tabela já colocada no desenho.

**Conclusão:** painel de BOM e configuração persistente devem ter identidade própria, separada do objeto gráfico.

### B03

[BOM Columns](https://help.bricsys.com/en-us/document/bricscad-mechanical/assembly-design/bill-of-materials/bom-columns). **Evidência: direta.**

Documenta propriedades, fórmulas, agrupamento, agregação, colunas ocultas e papéis de numeração/nome/quantidade.

**Conclusão:** critério de agrupamento deve ser explícito e não depender apenas das colunas visíveis. Preservar personalização visual durante atualizações.

### B04

[Standard Mechanical Components — V22](https://help.bricsys.com/document/GD_standardmechanicalcomponents/V22/EN_US). **Evidência: indexada.**

Conteúdo paramétrico é inserido pela biblioteca e editado nas propriedades/navegador; o conjunto de categorias inclui fixação, peças de máquina e perfis, entre outras.

**Conclusão:** catálogo e propriedades precisam operar sobre parâmetros compartilhados. Quantidade anunciada de tamanhos não foi adotada como meta do OpenCAD.

### B05

[Mechanical Workspace](https://help.bricsys.com/en-us/document/bricscad-mechanical/getting-started/mechanical-workspace). **Evidência: direta.**

O ambiente reúne ferramentas, navegador mecânico, biblioteca, propriedades e gerenciador de BOM.

**Conclusão:** a aba do OpenCAD precisa de painéis auxiliares e seleção cruzada. Uma faixa de opções isolada não resolve gerenciamento de conjuntos.

### B06

[Sheet Metal Global and Feature Properties — V26](https://help.bricsys.com/en-us/document/bricscad-mechanical/sheet-metal/sheet-metal-global-and-feature-properties?version=V26). **Evidência: indexada.**

As propriedades de chapa incluem parâmetros de material/espessura, dobras, alívios e representação planificada, com fator K e tabela de dobra.

**Conclusão:** chapas exigem semântica própria e dados de processo; manter como fase separada do detalhamento mecânico 2D.

### B07

[Bend Table](https://help.bricsys.com/en-us/document/bricscad-mechanical/sheet-metal/bend-table). **Evidência: indexada.**

Relaciona parâmetros de dobra a dados empíricos e descreve persistência tabular e condições de uso.

**Conclusão:** futuras regras de planificação devem ser calibradas e versionadas por material, espessura e processo; não apresentar um fator genérico como validação universal de fabricação.

### B08

[Sheet Metal Commands and Toolbars — V27](https://help.bricsys.com/en-us/document/bricscad-mechanical/sheet-metal/sheet-metal-commands-and-toolbars?version=V27). **Evidência: indexada.**

O índice inclui criação/edição de recursos, planificação e exportação da representação plana para fluxos de fabricação.

**Conclusão:** preparar geometria de fabricação e gerar código NC são escopos diferentes; o segundo exige contrato específico com máquinas e pós-processadores.

## 5. DraftSight Mechanical e Mechanical Toolbox

### D01

[Mechanical Toolbox Bills of Materials — Help 2025](https://help.solidworks.com/2025/English/DraftSight/DraftSightSW/c_toolbox_bills_of_materials.htm). **Evidência: indexada.**

O fluxo Toolbox descrito utiliza dados de balões para criar BOM e permite edição/exportação desses dados. A abertura direta retornou o contêiner do portal, sem o corpo funcional completo.

**Conclusão:** considerar migração e compreensão de desenhos baseados em balões. No domínio próprio, preferir ocorrência física como fonte para evitar perda de quantidade ao apagar uma anotação.

### D02

[Creating and Placing Part References — DraftSight Mechanical, Help 2024](https://help.solidworks.com/2024/english/DraftSight/DraftSightMech/t_creating_and_placing_part_references.htm). **Evidência: indexada.**

Identifica criação e colocação de referências de peças, inclusive sem anexação direta à geometria. A abertura direta também não retornou o corpo do tópico.

**Conclusão:** referência de peça é uma ponte para desenhos legados; distinguir esse fluxo do Toolbox em D01.

### D03

[Mechanical Revision Tables — Help 2026](https://help.solidworks.com/2026/english/DraftSight/DraftSightSW/c_revision_tables.htm). **Evidência: indexada.**

Tabelas organizam linhas de revisão e símbolos vinculados, com opções para múltiplas folhas. O portal retornou apenas sua estrutura na abertura direta.

**Conclusão:** revisão tem dados e vínculos próprios; não deve depender somente do texto do carimbo ou de nuvens desenhadas.

### D04

[What's New SOLIDWORKS Products 2026 — capítulo DraftSight](https://files.solidworks.com/Supportfiles/Whats_new/2026/English/whatsnew.pdf). **Evidência: trechos indexados de PDF oficial; não leitura integral.**

O capítulo consultado inclui recursos de cotagem e organização, verificação de cotas e ferramenta de nesting em edições específicas. As entradas indexadas citam incrementos GA, SP1 e SP2; não assumir disponibilidade uniforme por edição ou atualização.

Complemento: [What's New SOLIDWORKS 2025 — capítulo DraftSight, solda](https://files.solidworks.com/Supportfiles/Whats_new/2025/English/whatsnew.pdf), **trechos indexados**, registra símbolos de solda e anexação a objetos.

**Conclusão:** cotagem, fabricação e documentação evoluem por entregas. Nesting é expansão de processo; não é requisito do MVP de detalhamento.

## 6. ZWCAD Mechanical / ZWCAD MFG

### Z01

[Introducing ZWCAD MFG 2026 — ZWSOFT, 04/06/2025](https://www.zwsoft.com/news/products/zwcad-mfg-2026-empowering-mechanical-engineers). **Evidência: direta, fabricante/comercial.**

Apresenta gerenciamento da estrutura de produto, manutenção de BOM entre desenhos, assistentes de ligação aparafusada e furos. Também declara uma faixa de compatibilidade ACM; não foi testada nesta pesquisa.

**Conclusão:** índice de projeto e assistentes por tarefa são bons candidatos após o MVP do desenho individual. Não adotar percentuais promocionais de produtividade como estimativa de ganho do OpenCAD.

### Z02

[Differences Between ZWCAD Standard, Professional, and MFG — ZWSOFT](https://www.zwsoft.com/user-guide/differences-between-zwcad-standard-professional-and-mfg). **Evidência: indexada, fabricante/comercial.**

A matriz separa os recursos CAD gerais das funções de fabricação: documentação, listas e balões, geradores e cálculos.

**Conclusão:** manter a aba Mecânica integrada ao CAD comum, acrescentando significado e automação de tarefas. Não duplicar ferramentas de desenho básicas já existentes.

## 7. FreeCAD

Os documentos abaixo são do repositório oficial de documentação em evolução. Marcações de versão presentes no conteúdo não equivalem a uma auditoria de uma instalação estável específica.

### F01

[TechDraw Workbench — documentação oficial](https://github.com/FreeCAD/FreeCAD-documentation/blob/main/wiki/TechDraw_Workbench.md). **Evidência: direta pelo [arquivo de texto](https://raw.githubusercontent.com/FreeCAD/FreeCAD-documentation/main/wiki/TechDraw_Workbench.md).**

Apresenta páginas, vistas projetadas, cortes, detalhes, anotações e exportação da documentação produzida a partir de modelos.

**Conclusão:** documentação 3D deve ter modelo de vistas e referências próprias; uma projeção achatada não fornece toda essa associatividade.

### F02

[Assembly Workbench — documentação oficial](https://github.com/FreeCAD/FreeCAD-documentation/blob/main/wiki/Assembly_Workbench.md). **Evidência: direta pelo [arquivo de texto](https://raw.githubusercontent.com/FreeCAD/FreeCAD-documentation/main/wiki/Assembly_Workbench.md).**

Inclui criação de montagem, inserção de componentes, juntas, vistas explodidas e BOM, com recursos marcados por versão.

**Conclusão:** árvore de produto, documentação e solucionador de juntas devem ter fronteiras claras. Compartilhar IDs e ocorrências é útil; prometer cinemática completa a partir da estrutura 2D seria incorreto.

### F03

[FEM Workbench — documentação oficial](https://github.com/FreeCAD/FreeCAD-documentation/blob/main/wiki/FEM_Workbench.md). **Evidência: direta pelo [arquivo de texto](https://raw.githubusercontent.com/FreeCAD/FreeCAD-documentation/main/wiki/FEM_Workbench.md).**

Separa pré-processamento, execução de solver e pós-processamento, com dependências externas e diferenças de instalação entre plataformas.

**Conclusão:** prever um adaptador de análise separado e capacidade desktop quando houver processos externos. A execução em navegador precisa de solução própria e não deve ser prometida por analogia.

## 8. Comparação orientada a decisões

| Decisão | Evidência | Escolha proposta e justificativa |
|---|---|---|
| Onde começa a produtividade mecânica | A01/A04, B01, Z02 | Perfil + objeto semântico + comandos comuns; benefícios surgem da coerência entre operações. |
| Fonte da quantidade | A08/A09/A10, D01/D02 | Ocorrência física independente da anotação, com conversores para fluxos legados. |
| Conteúdo versus geometria | A06/A07, B04 | Família parametrizada e manifestos; representação gráfica não é a definição completa da peça. |
| Estrutura versus montagem 3D | A10, F02 | Conjunto 2D primeiro; juntas/solver como ampliação específica. |
| Ocultação | A12 | Relação de representação; evitar alteração destrutiva como comportamento padrão. |
| Normas | A15–A18, A24/A25 | Revisão fixada no objeto; migração explícita e padrões empresariais identificados. |
| Reutilização entre arquivos | A11, Z01 | Índice de projeto reconstruível, referências com revisão e diagnóstico de ausências. |
| Compatibilidade | B01, A24/A25 | Níveis e testes por formato/tipo, preservação de originais com objetos desconhecidos. |
| Engenharia | A21–A23/A26–A28/A30, F03 | Geometria e cálculo separados; validação técnica antes da liberação de resultados. |
| Fabricação ampliada | B06–B08, D04 | Plano de processo próprio para chapas/nesting/CAM, depois do produto de detalhamento. |

## 9. Pendências de pesquisa para as fases de implementação

1. **Normas:** inventário de edições ISO/ASME/ABNT, acesso autorizado e revisão por especialista. A pesquisa de Help não certifica conformidade.
2. **Dados dimensionais:** origem redistribuível para cada família, tamanho, material e capacidade; revisar fronteiras de faixas nominais.
3. **Formato ACM:** fixtures autorizadas por versão e tipo; estudar apenas os contratos públicos disponíveis e medir retenção do codec fixado.
4. **DraftSight:** revisar o corpo completo das páginas Mechanical/Toolbox e os fluxos atuais quando acessíveis; não extrapolar trechos indexados.
5. **Projeção e topologia:** verificar IDs persistentes oferecidos pelo kernel usado no checkout; executar prova de referência entre regenerações.
6. **Solvers e licenças:** selecionar alternativas compatíveis com o projeto somente quando os métodos de cálculo e plataformas estiverem definidos.
7. **Chapas/CAM:** requisitos de materiais, equipamentos e dados de calibração com usuários-piloto; separar contorno DXF de código de máquina.
8. **Usabilidade:** validar terminologia pt-BR, dimensão de tela, navegação e tarefas-piloto com desenhista/projetista mecânico.

Essas pendências devem originar tarefas de F0 ou das expansões indicadas. Não invalidam o backlog inicial, mas delimitam o que ainda não pode ser anunciado como compatibilidade ou conformidade comprovadas.
