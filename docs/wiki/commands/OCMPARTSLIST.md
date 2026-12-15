---
summary: Insere uma TABLE derivada da BOM mecânica.
related: OCMBOM, OCMUPDATE, OCMAUDIT
ribbon: Mecânica › Documentação mecânica
---

## Uso

1. No modelo ou em um layout, execute OCMPARTSLIST. Para inserir no papel, saia da viewport e indique o ponto no papel.
2. Capture ou digite o ponto de inserção; Esc cancela.

Na criação, cada coluna mede pelo menos 25 mm e se alarga conforme o cabeçalho e os valores iniciais.

Cria entidade TABLE real com vínculo à BOM. A prévia é somente uma indicação aproximada de posição, não a tabela final. OCMUPDATE atualiza os valores; posicionamento, estilo e dimensões da tabela são preservados pelo adaptador no escopo suportado.

## Histórico e limites da F1

Esc cancela a entrada sem alterar o desenho. As alterações confirmadas usam o histórico snapshot existente: UNDO e REDO abrangem entidades e metadados mecânicos do documento de origem. A faixa Mecânica e a linha de comando iniciam o mesmo fluxo; campos com espaços aceitam texto livre. Identificadores digitados são handles hexadecimais do desenho atual.

A F1 trabalha com referências explícitas de geometria 2D e BOM plana do desenho. O perfil inicial é métrico autoral, sem declaração de conformidade normativa. Cópia/colagem genérica, blocos aninhados, projeto multifolha e interoperabilidade semântica ACM não são certificados por estes comandos. A prévia de lista é um retângulo de posicionamento aproximado; a de balão mostra a linha guia. O aplicativo visual não foi executado nesta entrega.
