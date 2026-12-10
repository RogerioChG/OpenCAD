---
summary: Lista a BOM plana do desenho na linha de comando.
related: OCMBOM, OCMUPDATE, OCMAUDIT
ribbon: Mecânica › Documentação mecânica
---

## Uso

Execute OCMBOM. O resultado apresenta item, código, revisão, descrição, quantidade, material e variante.

É uma consulta, sem alteração nem etapa de histórico. Ocorrências físicas somam; vistas adicionais e balões não somam. Não é um editor em painel nem uma BOM hierárquica.

## Histórico e limites da F1

Esc cancela a entrada sem alterar o desenho. As alterações confirmadas usam o histórico snapshot existente: UNDO e REDO abrangem entidades e metadados mecânicos do documento de origem. A faixa Mecânica e a linha de comando iniciam o mesmo fluxo; campos com espaços aceitam texto livre. Identificadores digitados são handles hexadecimais do desenho atual.

A F1 trabalha com referências explícitas de geometria 2D e BOM plana do desenho. O perfil inicial é métrico autoral, sem declaração de conformidade normativa. Cópia/colagem genérica, blocos aninhados, projeto multifolha e interoperabilidade semântica ACM não são certificados por estes comandos. A prévia de lista é um retângulo de posicionamento aproximado; a de balão mostra a linha guia. O aplicativo visual não foi executado nesta entrega.
