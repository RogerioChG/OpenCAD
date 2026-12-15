---
summary: Escolhe o perfil métrico padrão ou empresarial.
related: OCMBOM, OCMUPDATE, OCMAUDIT
ribbon: Mecânica › Preparação mecânica
---

## Uso

Execute OCMSETUP e escolha o perfil. Enter ou Esc cancela.

- **METRIC** usa milímetros, camadas `OCM_*`, estilo `OCM_METRIC_1` e altura de texto de 2,5 mm.
- **COMPANY** é uma sobrescrita empresarial em milímetros. Usa camadas `OCM_EMP_*`, estilo `OCM_EMP_1` e altura de texto de 3,5 mm.

Os dois perfis são autorais. A troca cria apenas os recursos ausentes e vale para novas entidades. As camadas e os estilos de objetos existentes permanecem como estavam. UNDO restaura o perfil anterior.

Na primeira configuração, um desenho sem unidade passa a usar milímetros. Confirme antes se as medidas estão em milímetros. Unidades incompatíveis ou divergentes do perfil salvo impedem a aplicação. A geometria nunca é redimensionada.
