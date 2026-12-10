# Fixture autoral MEC-001

`fixture.rs` gera a geometria e o domínio sem arquivos comerciais: uma placa
com referência física e vista lateral adicional, dois pinos da mesma chave BOM,
TABLE de 3 × 7 células e balão composto por círculo, texto e LEADER. O balão
referencia o primeiro pino. O desenho usa milímetros; não alega conformidade
normativa. `expected.json` registra os resultados esperados independentemente
da serialização e da aparência.

Desenhos gerados e reabertos duas vezes pelo caminho real `ocs_io`, em AC1032:
[DWG](MEC001_autoral_AC1032.dwg) · [DXF](MEC001_autoral_AC1032.dxf).
[generated_manifest.json](generated_manifest.json) registra origem, revisão,
Brasília e hashes dos arquivos. Eles são a saída da segunda passagem dos
casos 2018, não uma aprovação das outras versões da matriz.

**Baseline final: 2026-12-09 18:03:43–18:03:57, Brasília.** O comando combinado
aprovou 19 testes nativos e 3 reais, sem filtros/ignorados, exit 0; os 24 fontes
capturados ficaram estáveis e coincidem com o freeze de produção. A seleção C2
desta frente permanece em 13 combinações, descritas no relatório.

O domínio é construído pelas ações públicas `apply_metric_profile`,
`reference_part`, `add_view`, `create_parts_list` e `create_balloon`, e
gravado/reaberto por `store_document` e `load_document` da sessão. Os três
registros de definição (duas chaves BOM) são intencionais: duas referências
independentes de pino devem agregar quantidade 2. Todos os oito elementos
possuem XDATA e dicionário de extensão com XRecord autoral, além do STATE do
domínio. O teste exige conservação da identidade e do conteúdo desses registros.

Para gerar os DWG/DXF e snapshots sem adicionar binários ao repositório:

```sh
OCS_F0_EVIDENCE_DIR=/tmp/opencad-f0-evidence/io \
  cargo test --locked --offline -p ocs_session --test mechanical_f0_io \
  -- --nocapture --test-threads=1
```

Os 13 formatos/versões selecionados para C2 são testes independentes, com
duas gravações/reaberturas. DWG R14 tem uma regressão de capacidade separada:
exige unidade reaberta 0, diagnóstico `MEC_INVALID_UNITS`, recusa de perfil e
novas anotações métricas sem mutação e conservação dos demais dados autorais.
Ele não integra a seleção C2. Nenhum caso usa `ignore`.
No caminho `ocs_io`, o controle legado R14 gera ambas as passagens com
`document::Dwg` cru, exige ausência de `OCS_HEADER_INSUNITS` e somente então
carrega por `ocs_io::io::load_bytes`. Ele não chama `save_to_bytes` R14: a nova
preservação explícita de unidades é trabalho separado, fora da seleção F0 de
13 combinações. Os 13 casos positivos continuam usando salvar/ler reais.
Uma passagem mutável em todas as entidades limpa explicitamente o cache de
registros nativos DWG antes de cada gravação (o clone sozinho compartilha Arcs),
para exercitar o encoder na segunda passagem. A igualdade inclui o modelo completo,
payload exato, handles dos registros/dicionários/entidades, proprietários,
XDATA, geometria e células da TABLE. Não compara hash binário como prova
semântica. Falhas interrompem o caso e permanecem visíveis no resultado.
A projeção exclui apenas `ACAD_XREC_ROUNDTRIP`, grafo auxiliar nativo que o
codec gera para TABLECONTENT/TABLEGEOMETRY no DXF moderno. O desenho decodificado
integral continua disponível em `*-decoded.json`; todos os registros OCS,
estilos efetivos de texto, dimensões e dados autorais continuam exigidos.

O consumidor combinado abaixo chama o caminho real `ocs_io::io::save_to_bytes`
e `load_bytes`. É gerado em `/tmp`, com lockfile inicial copiado deste checkout;
não adiciona dependência cíclica de `ocs_io` a `ocs_session` nem altera manifests
existentes. As dependências transitivas da aplicação são grandes; o cache
`target` do checkout é reutilizado por padrão.

```sh
OCS_F0_EVIDENCE_DIR=/tmp/opencad-f0-evidence/io \
  python3 docs/mechanical/fixtures/f0/run_real_io.py
```

O relatório [F0_PERSISTENCIA.md](../../F0_PERSISTENCIA.md) distingue os formatos
efetivamente exercitados, as falhas e os limites do gate. Uma fixture própria
não comprova interoperabilidade com AutoCAD Mechanical ou outro CAD externo.

A suíte nativa e a real podem ocupar uma única janela de build, sequencialmente:

```sh
OCS_F0_EVIDENCE_DIR=/tmp/opencad-f0-evidence/io-capabilities \
  python3 docs/mechanical/fixtures/f0/run_validation.py combined-frozen \
    python3 docs/mechanical/fixtures/f0/run_all.py
```

Para investigar uma futura correção do codec, o diagnóstico estrito continua
opt-in e deve falhar enquanto houver perda de unidades em DWG R14:

```sh
OCS_F0_STRICT_R14=1 python3 docs/mechanical/fixtures/f0/run_validation.py strict-r14 \
  cargo test --locked --offline -p ocs_session --test mechanical_f0_io \
  dwg_r14_incompatible_units_and_metric_guard -- --nocapture --test-threads=1
```

**Histórico em 2026-12-09:** o checkpoint 17:52 aprovou 19+3 testes, mas a
captura registrou mudanças concorrentes de produção em I/O/save. Seus logs
permanecem preservados e não validam a alteração concorrente. O controle legado
sem registro foi então ajustado e executado com sucesso na baseline final
congelada acima. A preservação positiva R14 do novo adaptador continua fora
desta seleção F0 e pertence à tarefa separada do responsável pela persistência.
