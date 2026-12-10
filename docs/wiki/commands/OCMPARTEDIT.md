---
summary: Edita as propriedades da definição de peça de uma referência.
related: OCMBOM, OCMUPDATE, OCMAUDIT
ribbon: Mecânica › Peças mecânicas
---

## Uso

1. Selecione uma geometria já identificada como peça, previamente ou no comando; é possível digitar o handle hexadecimal.
2. Edite código, descrição, material, revisão e variante. Os prompts mostram os valores atuais.
3. Enter mantém o campo; `-` limpa um campo opcional. O último campo confirma.

A edição atua na definição da peça. Itens agrupados na BOM usam código/revisão/variante/material. Para sincronizar anotações derivadas use OCMUPDATE quando necessário.

## Histórico e limites da F1

Esc cancela a entrada sem alterar o desenho. As alterações confirmadas usam o histórico snapshot existente: UNDO e REDO abrangem entidades e metadados mecânicos do documento de origem. A faixa Mecânica e a linha de comando iniciam o mesmo fluxo; campos com espaços aceitam texto livre. Identificadores digitados são handles hexadecimais do desenho atual.

A F1 trabalha com referências explícitas de geometria 2D e BOM plana do desenho. O perfil inicial é métrico autoral, sem declaração de conformidade normativa. Cópia/colagem genérica, blocos aninhados, projeto multifolha e interoperabilidade semântica ACM não são certificados por estes comandos. A prévia de lista é um retângulo de posicionamento aproximado; a de balão mostra a linha guia. O aplicativo visual não foi executado nesta entrega.
