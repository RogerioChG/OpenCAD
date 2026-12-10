---
summary: Identifica geometria existente como uma ocorrência física de peça.
related: OCMBOM, OCMUPDATE, OCMAUDIT
ribbon: Mecânica › Peças mecânicas
---

## Uso

1. Selecione previamente a geometria ou selecione durante o comando e pressione Enter. Também pode digitar handles hexadecimais separados por espaço ou vírgula, e Enter para concluir a seleção.
2. Informe código, descrição, material, revisão e variante, um campo por vez.
3. O último campo confirma a operação inteira.

Código é obrigatório. Enter mantém o valor atual; `-` limpa um campo opcional. Cada referência criada representa uma ocorrência física; para uma segunda vista da mesma ocorrência use OCMVIEWREF.

## Histórico e limites da F1

Esc cancela a entrada sem alterar o desenho. As alterações confirmadas usam o histórico snapshot existente: UNDO e REDO abrangem entidades e metadados mecânicos do documento de origem. A faixa Mecânica e a linha de comando iniciam o mesmo fluxo; campos com espaços aceitam texto livre. Identificadores digitados são handles hexadecimais do desenho atual.

A F1 trabalha com referências explícitas de geometria 2D e BOM plana do desenho. O perfil inicial é métrico autoral, sem declaração de conformidade normativa. Cópia/colagem genérica, blocos aninhados, projeto multifolha e interoperabilidade semântica ACM não são certificados por estes comandos. A prévia de lista é um retângulo de posicionamento aproximado; a de balão mostra a linha guia. O aplicativo visual não foi executado nesta entrega.
