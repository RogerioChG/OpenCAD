---
summary: Copia uma ocorrência física com deslocamento.
related: OCMPARTREF, OCMVIEWREF, OCMBOM, OCMAUDIT
ribbon: Mecânica › Editar
---

## Uso

1. No espaço do modelo, selecione uma peça ou uma vista da peça e execute OCMCOPY. Também é possível indicar a referência depois de iniciar o comando.
2. Especifique o ponto base e o ponto de destino. Esc cancela antes do segundo ponto.
3. Confira o acréscimo de uma unidade em OCMBOM. UNDO desfaz a operação inteira.

A nova ocorrência compartilha a definição original. A cópia inclui vistas adicionais, balões vinculados e projeções das tabelas de materiais. Para representar a mesma peça em outra vista sem somar uma unidade, use OCMVIEWREF.

A F1 aceita translação de uma ocorrência simples em milímetros com auditoria limpa. As entidades copiadas precisam estar no espaço do modelo, inclusive as tabelas e os balões incluídos na operação. Faça as cópias antes de documentar no layout.
