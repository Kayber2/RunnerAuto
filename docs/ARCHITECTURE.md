# Arquitetura e integrações

RunnerAuto é um aplicativo Rust com interface egui/eframe. O registro em `src/project_registry.rs` define os projetos e capacidades; `src/integrations/mod.rs` define o contrato `PortAdapter` e os adaptadores implementam a execução específica. `src/main.rs` coordena a interface e o estado do aplicativo. Os catálogos nativos e `src/settings_page.rs` representam opções gráficas; `src/performance_profiles.rs` concentra os perfis. Não inferir suporte a GPU ou parâmetros a partir de nomes de tecnologias.

## Dados e recuperação

`src/storage_layout.rs` organiza dados por GPU, projeto e release. `src/recovery.rs`, `src/session_backup.rs`, `src/save_monitor.rs` e `src/rollback.rs` tratam recuperação e backups. Preservar dados existentes, validar manifestos e não mesclar snapshots conflitantes. A compatibilidade de saves entre releases depende do motor.

## Interface e localização

O estilo compartilhado está em `src/style/`; consulte [referência visual](development/RUNNERAUTO-STYLE.md). A localização usa `pt-BR`, `en-US` e `es-ES`, com modo Auto. As frases contextuais usam `tr()` e os recursos modulares ficam em `assets/i18n/locales/`. Execute `python scripts/i18n_sync.py` e `python scripts/i18n_validate.py --strict` após alterações. Não editar o catálogo gerado isoladamente.

## Validação

Execute `cargo check --locked` e `cargo test --locked`. Teste também a execução real em cada plataforma e motor afetado. Consulte [atualizador](UPDATE-SYSTEM.md) e [compilação Linux](BUILD-LINUX.md).
