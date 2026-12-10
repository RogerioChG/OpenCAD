---
summary: Fixa ou libera o número de item de uma peça na BOM.
related: OCMBOM, OCMUPDATE, OCMAUDIT
ribbon: Mecânica › Documentação mecânica
---

## Uso

1. Selecione uma referência de peça (ou digite seu handle hexadecimal).
2. Digite um inteiro positivo para fixar o número do item; digite `0` para liberar a fixação.

Uma colisão com número reservado é rejeitada sem alterar o desenho. A numeração pertence ao item agrupado da BOM, portanto referências da mesma chave compartilham o número. OCMRENUMBER respeita fixados e pode renumerar itens liberados. Listas e balões são atualizados atomicamente.

## Histórico e limites da F1

Esc cancela a entrada sem alterar o desenho. As alterações confirmadas usam o histórico snapshot existente: UNDO e REDO abrangem entidades e metadados mecânicos do documento de origem. A faixa Mecânica e a linha de comando iniciam o mesmo fluxo; campos com espaços aceitam texto livre. Identificadores digitados são handles hexadecimais do desenho atual.

A F1 trabalha com referências explícitas de geometria 2D e BOM plana do desenho. O perfil inicial é métrico autoral, sem declaração de conformidade normativa. Cópia/colagem genérica, blocos aninhados, projeto multifolha e interoperabilidade semântica ACM não são certificados por estes comandos. A prévia de lista é um retângulo de posicionamento aproximado; a de balão mostra a linha guia. O aplicativo visual não foi executado nesta entrega.
