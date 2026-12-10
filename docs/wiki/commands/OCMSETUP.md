---
summary: Aplica o perfil mecânico métrico.
related: OCMBOM, OCMUPDATE, OCMAUDIT
ribbon: Mecânica › Preparação mecânica
---

## Uso

1. Execute OCMSETUP.
2. Confirme com o botão Metric ou digite METRIC. Enter ou Esc cancela.

Cria/reutiliza camadas e configuração métrica da sessão de forma idempotente. A geometria existente não é redimensionada: confirme a coerência das unidades do desenho antes de aplicar. Não há opção imperial nesta F1.

## Histórico e limites da F1

Esc cancela a entrada sem alterar o desenho. As alterações confirmadas usam o histórico snapshot existente: UNDO e REDO abrangem entidades e metadados mecânicos do documento de origem. A faixa Mecânica e a linha de comando iniciam o mesmo fluxo; campos com espaços aceitam texto livre. Identificadores digitados são handles hexadecimais do desenho atual.

A F1 trabalha com referências explícitas de geometria 2D e BOM plana do desenho. O perfil inicial é métrico autoral, sem declaração de conformidade normativa. Cópia/colagem genérica, blocos aninhados, projeto multifolha e interoperabilidade semântica ACM não são certificados por estes comandos. A prévia de lista é um retângulo de posicionamento aproximado; a de balão mostra a linha guia. O aplicativo visual não foi executado nesta entrega.
