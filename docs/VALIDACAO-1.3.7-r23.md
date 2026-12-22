# Auditoria da revisão 23 — RunnerAuto 1.3.7

Base: RunnerAuto-1.3.7-Source-r22.zip, mantida sem alterações.

## Evidências e correções

| Problema | Correção |
| --- | --- |
| Desinstalação preservava pacotes em Download | Fluxo comum `remove_library_port` identifica a raiz real da instalação, fabricante, projeto e tag. Verifica a hierarquia antes de remover, apaga a release e poda contêineres vazios. Não apaga releases diferentes ou arquivos de outras GPUs. Não aplica a vínculos externos. |
| PengVIn Cache abria o explorador | Usa CacheDialog, CacheScanned e ClearCache compartilhados; calcula o tamanho em worker, permite confirmação e impede iniciar limpeza durante execução gerenciada. Cache XDG padrão é limpo; caminhos customizados limitados a subdiretórios reconhecidos. |
| Exit status 2, FOV 96.0 esperado u32 | O editor usava o incremento 2.0 para classificar o valor como float. Normalização de campos inteiros por catálogo e dos quatro FOVs explícitos em leitura, validação, edição, salvamento e exportação; preserva floats legítimos. |
| Falha intermitente na instalação | Espera disponibilidade do nó, três checkouts independentes com fallback do seed, tratamento de saída do script já existente, detalhes finais do log e retry na mesma raiz. O log real de instalação que falhou não foi fornecido; a causa exata não foi reproduzida. |

## Testes executados neste ambiente

- `python scripts/i18n_sync.py`: 2.030 chaves por idioma.
- `python scripts/i18n_validate.py --strict`: 0 ausentes, 0 erros.
- `python scripts/audit_install_processing_i18n.py`: PASS (76 mensagens x 3).
- `python scripts/audit_requested_localization.py --strict`: PASS.
- `python scripts/localization/apply_preset_descriptions.py`: PASS (381 valores).
- Auditorias de performance profiles e smart game mode: PASS.
- `python scripts/test_pengvin_install_retry.py`: PASS (2 testes offline de falha parcial e falha total).
- `bash -n scripts/pengvin-linux.sh scripts/package-linux.sh`: PASS.

## Testes Rust adicionados, ainda não executados

- FOV legado 96.0, quatro campos, serialização TOML, exportação/importação e rejeição de fração.
- Desinstalação com downloads de outra GPU/release preservados, vínculo externo preservado, proteção contra symlink.
- Alvos cache padrão/customizado, preservação de saves e rejeição de symlink.

## Limitações e compilação local

`cargo check --locked` e `cargo test --locked` retornaram 127: executável Cargo ausente. Rust não está instalado no ambiente; tentativa de acesso ao servidor de distribuição do Rust expirou. Não houve compilação, validação de UI em runtime ou teste de instalação real com rede/Radicle/Distrobox nesta revisão. A r22 binária não foi reutilizada nem renomeada como r23.

Em uma instalação com Rust/Cargo e dependências do projeto:

```sh
cargo check --locked
cargo test --locked
cargo build --release --locked
bash scripts/package-linux.sh target/release/runnerauto
```

O empacotador gera o .run r23 e SHA-256 em dist/linux. No Windows, execute cargo check/test/build no PowerShell ou os scripts de build existentes. Esta entrega contém código-fonte; nenhuma afirmação de teste nativo no Windows/Linux é feita.
