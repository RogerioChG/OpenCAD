---
summary: Insere um balão vinculado ao item de uma ocorrência.
related: OCMBOM, OCMUPDATE, OCMAUDIT
ribbon: Mecânica › Documentação mecânica
---

## Uso

1. Selecione a geometria de uma peça existente (ou digite seu handle).
2. Capture ou digite o ponto da seta.
3. Capture ou digite a posição do texto.

A prévia mostra a linha guia. Um segundo balão da mesma ocorrência não aumenta a quantidade. OCMRENUMBER atualiza os números derivados. Apagar um balão não remove a ocorrência.

No espaço do papel, saia da viewport. Escolha pelo identificador hexadecimal da ocorrência exibido na linha de comando. Indique seta e texto em coordenadas do papel. A posição da seta é manual e não acompanha o deslocamento da viewport.

ERASE ou Delete sobre qualquer componente de um balão íntegro apaga juntos o texto, o círculo, a linha de chamada e o registro. UNDO restaura o conjunto e REDO o apaga novamente. Componentes protegidos impedem a remoção do conjunto.

## Histórico e limites da F1

Esc cancela a entrada sem alterar o desenho. As alterações confirmadas usam o histórico snapshot existente: UNDO e REDO abrangem entidades e metadados mecânicos do documento de origem. A faixa Mecânica e a linha de comando iniciam o mesmo fluxo; campos com espaços aceitam texto livre. Identificadores digitados são handles hexadecimais do desenho atual.

A F1 trabalha com referências explícitas de geometria 2D e BOM plana do desenho. O perfil inicial é métrico autoral, sem declaração de conformidade normativa. Cópia/colagem genérica, blocos aninhados, projeto multifolha e interoperabilidade semântica ACM não são certificados por estes comandos. A prévia de lista é um retângulo de posicionamento aproximado; a de balão mostra a linha guia. O aplicativo visual não foi executado nesta entrega.
