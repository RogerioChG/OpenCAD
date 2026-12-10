---
summary: Fecha a sessão do projeto elétrico ativo.
related: AESAVEPROJECT, AEOPENPROJECT
web: Em desenvolvimento; exige electrical-project e SQLite/OPFS, sem aceite F1 integrado no navegador.
---

> **Em desenvolvimento (F1).** Disponível somente em compilações com a feature opt-in `electrical-project`. A descrição segue as rotas presentes no código; não declara validação integrada, F1 concluída ou liberação de AppImage.

## Uso

Digite AECLOSEPROJECT com um projeto ativo.

## Parâmetros

Sem parâmetros próprios de linha de comando; usa o projeto e, quando indicado, a seleção do Gerenciador.

## Resultado

Solicita o fechamento da sessão e limpa o estado do Gerenciador de Projeto.

## Limites

- Não executa o comando Salvar projeto nem fecha as abas de desenho; salve alterações com AESAVEPROJECT antes quando necessário.
- Não apaga o manifesto, o banco lógico, os desenhos ou tarefas.
- A liberação e reabertura do armazenamento no navegador têm validação própria; o registro do comando não comprova esse aceite.
