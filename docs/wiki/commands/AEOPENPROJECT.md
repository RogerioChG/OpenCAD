---
summary: Abre um projeto elétrico nativo existente.
related: AENEWPROJECT, AECLOSEPROJECT, AEIMPORTPROJECT
web: Em desenvolvimento; exige electrical-project e SQLite/OPFS, sem aceite F1 integrado no navegador.
---

> **Em desenvolvimento (F1).** Disponível somente em compilações com a feature opt-in `electrical-project`. A descrição segue as rotas presentes no código; não declara validação integrada, F1 concluída ou liberação de AppImage.

## Uso

Digite AEOPENPROJECT ou AEOPENPROJECT "caminho/projeto.ocep".

## Parâmetros

| Campo | Uso |
| --- | --- |
| **Caminho opcional** | Manifesto .ocep. Sem caminho, o desktop abre um seletor de arquivo. |

## Resultado

Lê o manifesto e o banco lógico existente, confere o dono e carrega funções e tarefas do projeto.

## Limites

- Banco permanente ausente não é recriado. Versão incompatível, dono diferente e projeto já em uso geram erro.
- No navegador, use o caminho de um projeto OPFS ou a lista de recentes; sem caminho, a rota orienta importar um pacote completo.
- Abrir o projeto não abre automaticamente todas as suas folhas.
