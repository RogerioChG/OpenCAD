---
summary: Solicita uma cópia independente do projeto com novo dono lógico.
related: AEZIPPROJECT, AEIMPORTPROJECT, AESAVEPROJECT
web: Em desenvolvimento; exige electrical-project e SQLite/OPFS, sem aceite F1 integrado no navegador.
---

> **Em desenvolvimento (F1).** Disponível somente em compilações com a feature opt-in `electrical-project`. A descrição segue as rotas presentes no código; não declara validação integrada, F1 concluída ou liberação de AppImage.

## Uso

Salve as folhas do projeto e execute AECOPYPROJECT; no desktop escolha o destino .ocep.

## Parâmetros

Sem parâmetros próprios de linha de comando; usa o projeto e, quando indicado, a seleção do Gerenciador.

## Resultado

Captura o pacote do projeto e solicita cópia com novo GUID de projeto, novos nomes de banco lógico/índice e nome acrescido de copy.

## Limites

- A cópia conserva GUIDs e vínculos internos; novo GUID do projeto não significa renovar cada objeto.
- O destino deve estar livre. A rota não oferece ainda modelo personalizado de renomeação de todas as folhas.
- Folhas abertas com alterações impedem copiar. Tarefas pendentes e erros de recuperação podem impedir o remapeamento.
- No navegador a rota prepara outro projeto OPFS. Cópia/ZIP/restauração completos continuam sujeitos ao aceite F1.
