---
summary: Regenera os dados das listas e balões mecânicos.
related: OCMBOM, OCMUPDATE, OCMAUDIT
ribbon: Mecânica › Verificação mecânica
---

## Uso

Execute OCMUPDATE e confirme com Apply/APPLY. Enter ou Esc cancela. Atualiza as anotações derivadas da BOM no desenho atual, preservando os ajustes de apresentação suportados pelo adaptador. Não reconstrói automaticamente referências cuja geometria foi apagada.

## Histórico e limites da F1

Esc cancela a entrada sem alterar o desenho. As alterações confirmadas usam o histórico snapshot existente: UNDO e REDO abrangem entidades e metadados mecânicos do documento de origem. A faixa Mecânica e a linha de comando iniciam o mesmo fluxo; campos com espaços aceitam texto livre. Identificadores digitados são handles hexadecimais do desenho atual.

A F1 trabalha com referências explícitas de geometria 2D e BOM plana do desenho. O perfil inicial é métrico autoral, sem declaração de conformidade normativa. Cópia/colagem genérica, blocos aninhados, projeto multifolha e interoperabilidade semântica ACM não são certificados por estes comandos. A prévia de lista é um retângulo de posicionamento aproximado; a de balão mostra a linha guia. O aplicativo visual não foi executado nesta entrega.
