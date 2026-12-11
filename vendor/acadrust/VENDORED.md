# acadrust — origem e alteração local proposta

> Atualizado em 11/12/2026 no primeiro merge do upstream do Open CAD Studio, que
> passou a usar o acadrust `5dc5c6c0`. A cópia foi refeita a partir desse commit e
> as três alterações abaixo foram reaplicadas sem conflito (`git apply --3way`);
> a superfície de itens dos três arquivos continua igual à upstream, e o teste
> `tests/dxf_header_isolines.rs` passou 8/0 sobre a nova base. A versão anterior
> partia do commit `0ae3e9a9abe616487665b7fa60facb9a36aac916`.

Origem: https://github.com/hakanaktt/acadrust.git, commit
`5dc5c6c06044574681f76afb4304b209883e667b`, pacote `acadrust 0.6.9`, MPL-2.0.

Foram incluídos somente os **1.034 arquivos rastreados** desse commit, sem
`.git`, `.cargo-ok` não rastreado, hardlinks ao cache ou arquivos de build.
`LICENSE`, `THIRD_PARTY_NOTICES.md`, Cargo.toml, AGENTS e demais arquivos
originais foram preservados. Não foi removido nenhum dev-dep/feature upstream.

Alterações em produção, todas dentro de corpos de `fn` existentes e listadas
com hash upstream/local e justificativa em `OCS_UPSTREAM_SHA256.json`
(`production_changes`):

- `src/io/dxf/writer/section_writer.rs`: emite `$ISOLINES` como grupo 70 i16 no
  HEADER comum ASCII/binário (patch mínimo original SHA256
  `9a442ddaeb108dcfd3536a8e07d4dc09d2f412d6adfd14e3c737834646efa74e`) e a cor
  RGB de fundo do TABLEFORMAT (grupo 420);
- `src/io/dxf/reader/section_reader/table_content.rs`: lê essa cor RGB (420);
- `src/io/dwg/dwg_document_builder.rs`: TEXT/ATTRIB preservam o ponto de
  alinhamento decodificado.

Fonte do codec declarada pelo host: com o `[patch]` por path o Cargo.lock não
tem `source`; `crates/ocs_plugin_api/build.rs` e
`plugins/opencad-python/tools/stage-bundled.sh` declaram então a origem
upstream deste manifesto (`git+<source_url>?rev=<source_rev>#<source_rev>`).
Isso só vale enquanto tipos e assinaturas forem os do upstream:
`crates/ocs_plugin_api/tests/vendored_acadrust.rs` falha se um arquivo divergir
sem estar listado, se um hash local estiver desatualizado ou se a superfície de
itens (arquivo sem comentários, literais e corpos de `fn`) diferir da upstream
registrada em `item_surface_sha256`. Uma alteração nova exige registrar os
hashes e revisar essa superfície.

Adição de teste: `tests/dxf_header_isolines.rs`, mesmos oito probes literais da
prova isolada, SHA256
`4fef2b06825e99253a9be1423d8b78ee148bbe424dba4ed310cb9455dfd29605`.
Seu comentário inicial registra o estado histórico de autoria; essa fonte
congelada depois executou contra as libs reais baseline/corrigida: 4/4 -> 8/0.
Isso não é execução da suíte upstream nem validação desta integração no app.

Metadados adicionais locais: este VENDORED.md e OCS_UPSTREAM_SHA256.json
(origem/checksums originais e único delta, sem checksum circular do próprio
inventário). Prova e limites: `.validacoes/dxf-isolines-review-20261209/` no
workspace de desenvolvimento. Nenhum path de cache pessoal é usado pelo produto.

O workspace raiz exclui explicitamente vendor/acadrust e substitui a fonte git
por este path relativo. Cargo metadata offline nativa/wasm, com electrical-project,
confirmou instância única e exclusão de members/default_members em 10/12/2026.
O lock foi resolvido somente com a troca git->path de acadrust 0.6.9; os outros
888 packages ficaram idênticos, sem criterion/proptest/winit registry novos.
O manifest upstream fica intacto. São provas de metadata, não build/test do
layout vendor em IO/app/worker/browser nem aceite de distribuição.

Licença e notices originais acompanham a fonte. Distribuição da fonte modificada
e informação de disponibilidade correspondente ao executável devem ser revistas
no processo de entrega; esta identificação de origem não certifica conformidade
jurídica nem libera distribuição/AppImage.
