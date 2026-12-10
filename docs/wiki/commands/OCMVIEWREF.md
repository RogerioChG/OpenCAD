---
summary: Associa geometria de uma vista adicional à mesma ocorrência física.
related: OCMBOM, OCMUPDATE, OCMAUDIT
ribbon: Mecânica › Peças mecânicas
---

## Uso

1. Selecione uma referência de peça existente (ou digite seu handle).
2. Selecione a geometria da nova vista e pressione Enter; handles hexadecimais também são aceitos.

A nova vista não aumenta a quantidade da BOM. Não use OCMPARTREF para representar outra vista da mesma ocorrência física.

## Histórico e limites da F1

Esc cancela a entrada sem alterar o desenho. As alterações confirmadas usam o histórico snapshot existente: UNDO e REDO abrangem entidades e metadados mecânicos do documento de origem. A faixa Mecânica e a linha de comando iniciam o mesmo fluxo; campos com espaços aceitam texto livre. Identificadores digitados são handles hexadecimais do desenho atual.

A F1 trabalha com referências explícitas de geometria 2D e BOM plana do desenho. O perfil inicial é métrico autoral, sem declaração de conformidade normativa. Cópia/colagem genérica, blocos aninhados, projeto multifolha e interoperabilidade semântica ACM não são certificados por estes comandos. A prévia de lista é um retângulo de posicionamento aproximado; a de balão mostra a linha guia. O aplicativo visual não foi executado nesta entrega.
