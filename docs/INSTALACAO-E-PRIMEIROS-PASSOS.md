# Instalação e primeiros passos

## Para usuários finais — Windows

1. Abra a aba **Releases** do repositório RunnerAuto no GitHub.
2. Baixe o instalador `RunnerAuto-setup-x64.exe` e o `SHA256SUMS.txt` da mesma versão. A distribuição do portátil está temporariamente suspensa.
3. Confira o SHA-256 do instalador antes de executá-lo. Em caso de divergência ou alerta, interrompa a instalação e informe o mantenedor.
4. Abra `RunnerAuto.exe`.
5. Aguarde o catálogo consultar os repositórios oficiais. A conexão é necessária para consultar versões e baixar pacotes.
6. Em **Preferências → Instalação**, confira ou altere o diretório de gerenciamento. O padrão é `C:\Games\RunnerAuto`.

O RunnerAuto não inclui o jogo. Tenha o jogo original instalado e configure a pasta quando o projeto exigir.

## Compilar no Windows a partir do código-fonte

Requisitos: Rust estável, Cargo e Visual Studio Build Tools com componentes C++/MSVC.

```powershell
cargo check --locked
cargo test --locked
cargo build --release --locked --bin runnerauto
```

Ou execute `build_windows.bat` para gerar a versão Release e copiá-la para `dist\`. Para os instaladores, use `build_installers_windows.bat` (configuração em `packager.json`).

Para validar a implementação SHA-256 e os testes da preferência, execute `cargo check-SHA-256.bat` com duplo clique. Ele gera `check_sha256.log` na raiz; esse log é temporário e está coberto pelo `.gitignore`.

## Compilar no Linux

Instale Rust e as dependências gráficas do sistema. Em Debian/Ubuntu:

```bash
sudo apt update
sudo apt install build-essential pkg-config libx11-dev libxkbcommon-dev libwayland-dev
cargo build --release --locked
```

Pode ser necessário instalar bibliotecas adicionais conforme o backend gráfico. As integrações externas variam por plataforma; consulte [Projetos e compatibilidade](PORTS-E-COMPATIBILIDADE.md).

## Atualização

Abra o RunnerAuto e use o catálogo/ação de atualização. O aplicativo compara versões e baixa os pacotes oferecidos pelo upstream. Os pacotes UPDATE exigem uma instalação base quando assim definido pelo projeto; quando FULL está disponível, ele é preferido para instalação nova.

## Dados do usuário

A pasta raiz configurada contém `Ports/`, `Download/`, `logs/`, `cache/` e backups conforme os recursos usados. O caminho pode ser alterado nas preferências. Não apague a pasta inteira antes de exportar saves ou copiar backups importantes.

## Sincronização das dependências

Antes de executar comandos com `--locked` após alterar `Cargo.toml`, execute `cargo metadata --format-version 1`. Os scripts Windows sincronizam o lockfile automaticamente.
