---
summary: Edita metadados e substituições da folha do projeto (o desenho ativo ou a folha selecionada no gerenciador).
related: AEPROJECTPROPERTIES, AEPROPERTIES, AEPROJECT
---

> **Em desenvolvimento (F1).** Disponível somente em compilações com a feature opt-in `electrical-project`. A descrição segue as rotas presentes no código; não declara validação integrada, F1 concluída ou liberação de AppImage.

## Uso

Com uma folha do projeto ativa, execute AESHEETPROPERTIES pela linha de comando ou pela faixa: o formulário abre para o **desenho ativo**. Pelo botão **Propriedades da folha** do Gerenciador, o formulário abre para a folha selecionada no painel. Se o desenho ativo não for uma folha do projeto, o comando usa a folha selecionada no Gerenciador. Edite e aplique.

## Parâmetros

| Campo | Uso |
| --- | --- |
| **Configurações do projeto** | Número da folha, número do desenho, descrição, pasta, seção e subseção. |
| **Componentes** | Substituição do formato da tag. |
| **Números de fio** | Substituição do formato de fio. |
| **Referências cruzadas** | Substituição do formato da referência. |
| **Estilos** | Substituição da norma. |
| **Formato do desenho** | Substituição do espaçamento entre degraus. |

## Resultado

Grava os metadados e as substituições da folha no manifesto e mantém o bloco WD_M do desenho coerente: com a folha aberta, no mesmo passo de histórico; com a folha fechada, por uma tarefa da fila aplicada ao abrir e concluída ao salvar o projeto. Se a mudança trocar o modo de referência, as tags variáveis dos pais e os filhos associados em outras folhas acompanham.

## Limites

- Valor de substituição vazio usa o padrão do projeto; número e caminho da folha devem permanecer válidos e únicos.
- A rota não renomeia fisicamente o arquivo de desenho ao editar número/descrição.
- AEPROPERTIES edita os valores WD_M do documento da aba e possui escopo diferente.
