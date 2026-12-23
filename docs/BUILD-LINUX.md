# Build Linux x86_64 / Compilação Linux / Compilación Linux

Experimental Linux build support; building the launcher does not validate every project, GPU, desktop feature or distribution. Windows build scripts are unchanged. The build produces a portable ELF and a self-contained installer in `dist/linux`.

## Instalação por usuário no Bazzite e Linux x86_64

Abra o terminal na pasta que contém o arquivo e execute sem sudo.

```bash
bash RunnerAuto-1.3.9-Linux-r25-x86_64.run
```

Abra **RunnerAuto** pelo menu de aplicativos ou pelo atalho criado na área de trabalho do usuário. Um atalho de mesmo nome criado manualmente será preservado. O instalador usa a pasta de dados XDG do usuário, normalmente `~/.local/share`, e não solicita sudo. O binário fica em `runnerauto-app/runnerauto`, a entrada em `applications/io.github.Kayber2.RunnerAuto.desktop` e o ícone em `runnerauto-app/RunnerAuto.png` (junto ao aplicativo, com caminho exclusivo para não sobrescrever ícones de outros programas).

O atalho é criado na pasta indicada por `xdg-user-dir DESKTOP`; se ela não estiver configurada, o instalador usa `~/Desktop` ou `~/Área de Trabalho`. A entrada do menu e o atalho usam o mesmo ícone. Se a área de trabalho não permitir ícones executáveis, o RunnerAuto continuará disponível no menu de aplicativos.

Para verificar o conteúdo compactado antes da instalação, execute `bash RunnerAuto-1.3.9-Linux-r25-x86_64.run --verify`. Para desinstalar, execute `bash RunnerAuto-1.3.9-Linux-r25-x86_64.run --uninstall`. Configurações, ports, presets e saves são preservados. A verificação interna detecta corrupção acidental, mas não autentica o publicador.

O jogo e o PengVIn são instalados separadamente. Consulte [PengVIn](PENGVIN.md) para os requisitos e a importação de TOML.

## Proton no Linux

Ao instalar um projeto que depende de Proton (VODKA, MiniXS, Clancy, Sherex AMD, Project-Kovak, Larp More Better e Victory Bogdy), o RunnerAuto prepara o GE-Proton mais recente automaticamente. A primeira vez requer internet e pode demorar. **Instalados → Reparar dependências** faz a mesma verificação. O PengVIn não usa Proton. O `umu-run` continua como wrapper técnico para executar o runtime selecionado; a distribuição UMU-Proton não é mais oferecida nem selecionável. Larp More Better e Victory Bogdy são launchers Windows executados via GE-Proton em caráter experimental, não builds Linux nativas. Victory Bogdy V3.1.0 permanece limitado a AMD Radeon e CPU com AVX2, BMI2 e FMA.

O registro fica em `~/.local/share/RunnerAuto/Proton/setup-GE-Proton.log`, ou na pasta correspondente em XDG_DATA_HOME.

## Escolha de Proton no PERFIL

A preferência é independente por projeto para VODKA, MiniXS, Clancy, Sherex AMD, Project-Kovak, Larp More Better e Victory Bogdy. O PengVIn usa seu ambiente nativo. O menu consulta as pastas compatíveis da Steam local e da Steam Flatpak a cada três segundos enquanto o cartão estiver visível. A pesquisa cobre GE-Proton, Proton da Valve (incluindo Proton 11.0-3 e Proton Experimental), Proton-CachyOS e Proton-EM em `compatibilitytools.d`, `steamapps/common` e `~/.local/share/umu/compatibilitytools` das instalações/pastas padrão. Bibliotecas adicionais em outros discos não são enumeradas. Pastas `UMU-*` são filtradas e nunca aparecem como runtime selecionável; `umu-run` permanece apenas como wrapper de execução.

- **Auto sempre prioriza a versão GE-Proton mais recente detectada**, sem herdar `PROTONPATH` do processo pai. Se não houver uma pasta GE local, o RunnerAuto usa o identificador `GE-Proton` com `umu-run`, que resolve/baixa a versão necessária. A seleção automática é a mesma para todos os projetos gerenciados; não há preferência especial por projeto. Isso não garante compatibilidade de todos os ports.
- Uma seleção manual só é salva depois da confirmação na janela modal. A escolha vale apenas para o projeto atual e usa um prefixo separado por projeto e runtime. Se o caminho selecionado deixar de existir, volte para Auto ou selecione outra instalação. Nenhum pacote de Proton é incluído no instalador.
- A pasta de dados XDG contém RunnerAuto/Proton/Selections para as escolhas e RunnerAuto/Proton/SelectedPrefixes para os prefixos manuais, separados pelo projeto, caminho do Proton e conteúdo do arquivo version quando presente. O modo Auto continua usando os prefixos anteriores. Uma atualização em um caminho sem arquivo version pode reutilizar o prefixo manual.
- LarpCity recebe as variáveis no script Linux fornecido pelo port. A aplicação efetiva depende de o script respeitar essas variáveis. Nos ports externos integrados ao Proton, o RunnerAuto passa `PROTONPATH` e `WINEPREFIX` ao `umu-run`. Confira essas linhas e `Running` no log. Os saves internos do Wine podem variar por prefixo; o RunnerAuto não migra esses arquivos automaticamente.

## Windows 10/11 (WSL2)

In an administrator PowerShell, if WSL2 with a distribution is not yet installed:

```powershell
wsl --install -d Ubuntu-24.04
```

Restart if requested, open Ubuntu and complete its first-run user setup. Check `wsl --list --verbose` and select the desired default Linux distribution using `wsl --set-default <DistroName>` (prefer Ubuntu 24.04, WSL version 2). WSL needs a Linux Rust installation, independent of Windows Rust. Install stable Rust **inside the Linux terminal** following <https://rustup.rs/>; if Rustup already exists, run `rustup update stable`.

From the source root in Windows CMD or PowerShell:

```powershell
.\build_linux.bat --install-deps
.\build_linux.bat
```

The first command installs system development packages in the default Linux distribution (Ubuntu/Debian family) and may request its sudo password. It does not install Rust, projects or drivers. The second builds the launcher using WSL. The native executable and the versioned self-contained `.run` installer are written to `dist/linux/`; the executable is `RunnerAuto-linux-x86_64-Experimental`; its Cargo intermediate files normally live in the Linux filesystem for faster compilation. `RUNNERAUTO_LINUX_TARGET_DIR` can override the intermediate directory when set in Linux.

## Native Linux

Ubuntu 24.04 LTS and Debian-based systems are initial build targets, not certified runtime environments. Install stable Rust from <https://rustup.rs/>. From the repository root:

```bash
bash build_linux.sh --install-deps
bash build_linux.sh --check
bash build_linux.sh --test
bash build_linux.sh
./dist/linux/RunnerAuto-linux-x86_64-Experimental
```

On other distributions, install the equivalent C compiler, pkg-config, XCB, XKB, Wayland, OpenGL/EGL, OpenSSL, GTK and fontconfig development packages manually. The dependency installer is deliberately limited to Ubuntu/Debian-based systems. A graphical X11/Wayland session (or WSLg for interface testing) and suitable graphics drivers are required to open the UI. WSLg is not a guarantee of game/Proton compatibility. A build linked on a newer distribution may require a newer glibc on the destination machine; use a compatible build environment.

## Diagnostics / Diagnóstico

- `dist/linux/build.log`: release compiler output. `check.log` and `test.log` are generated by the corresponding options.
- Missing Cargo: install Rust inside Linux, not just Windows. Update stable if the lockfile or dependencies require a newer compiler.
- Missing libraries: run the dependency setup on Ubuntu/Debian, or install equivalents on the target distribution.
- WSL error: run `wsl --list --verbose`, confirm the default distribution starts, and complete first-run setup.
- Use `bash build_linux.sh` if a ZIP extraction removed the executable bit. Git attributes keep Bash scripts on LF line endings.
- An unsuccessful build does not overwrite the previous binary; check the exit code before distributing an artifact.

References: [Microsoft WSL install](https://learn.microsoft.com/en-us/windows/wsl/install), [WSL basic commands](https://learn.microsoft.com/en-us/windows/wsl/basic-commands), [eframe 0.29 dependencies](https://docs.rs/crate/eframe/0.29.0).

## Public Linux releases / Releases Linux

A release inclui `RunnerAuto-linux-x86_64-Experimental` (executável manual) e `RunnerAuto-1.3.9-Linux-r25-x86_64.run` (instalador por usuário). Para a maioria dos usuários, baixe o arquivo `.run`, abra o terminal na pasta Downloads e execute:

```bash
bash RunnerAuto-1.3.9-Linux-r25-x86_64.run
```

Não é necessário WSL, Wine, Rust, Cargo, `chmod` ou `sudo` no computador de destino. O arquivo `.run` contém o executável, o ícone e a licença; verifica o SHA-256 interno e instala a entrada do menu e o atalho da área de trabalho. Também é possível usar o executável Linux diretamente, mas ele não cria atalhos nem registra o aplicativo no menu.

The public build uses Ubuntu 24.04 and targets x86_64 GNU/Linux. It checks the ELF architecture and that the maximum required glibc symbol version does not exceed 2.39. The initial user build completed successfully (release mode); graphical operation and projects have not been certified. Other dynamically loaded graphics libraries and compatible drivers are still required.

Expected candidates: Ubuntu 24.04/26.04, Linux Mint 22.x, Debian 13, recent Fedora, updated Bazzite, Arch and CachyOS. SteamOS compatibility depends on its version and installed libraries. Ubuntu 22.04, Mint 21.x and Debian 12 have older glibc versions and are not supported by the initial 2.39 build. ARM64 is not supported. Do not replace the system glibc manually. Bazzite should be tested in desktop mode without modifying its immutable base. AppImage and Flatpak are not provided by this release process.

Maintainers: `bash build_linux.sh --publish` on Ubuntu 24.04 tests and rebuilds with Rust path remapping, checks ELF and glibc, scans for common private paths/tokens, creates the self-extracting `.run` installer and verifies its embedded payload before replacing the Linux build outputs. The Windows publisher calls this mode through the explicit Ubuntu-24.04 WSL distribution and includes both the raw Linux executable and `.run` installer in the release, covered by `SHA256SUMS.txt`. Logs and build outputs stay outside the published source. The privacy scan is not a guarantee against every possible sensitive string or media metadata.

## Linux r4 · Migração do Windows para LarpCity

1. Feche o jogo e exporte o progresso atual para uma pasta separada. Guarde o original do Windows.
2. Em **Instalados → LarpCity → Salvar → Importar save**, selecione a pasta original `7952987A` que contém `saves` e `storage`. Se aparecer um aviso sobre a ausência de storage, cancele e recupere o perfil completo.
3. Confira o destino na confirmação. O caminho esperado em uma instalação AMD nova é `Ports/Linux/AMD/LarpCity/data/7952987A`. A migração das instalações antigas exige um registro reconhecido e um destino livre.
4. O importador substitui slots do mesmo número na mesma conta, mescla storage e preserva arquivos locais sem conflito. Não copia as configurações do Windows. Um backup identificado como sendo de outro projeto continua bloqueado.
5. Carregue o slot importado. Se o jogo recomeçar, feche sem salvar. Compare a pasta indicada na linha de título que contém storage em `play.log` com o destino confirmado. Confira também a conta ativa.

Consulte a [FAQ do LarpCity](https://github.com/larpcity/larp/blob/main/docs/faq.md) e o [guia de migração](https://cnflarp.net/fixes/save-migration/).

### Outros projetos

Clancy, VODKA, MiniXS, Sherex, Kovak, Larp More Better e Victory Bogdy usam motores Windows via `umu-run` e Proton em caráter experimental, conforme a GPU e os requisitos de cada upstream. O assistente procura um `umu-run` funcional ou instala o wrapper com conferência SHA-256. A preparação de cada prefixo requer acesso à internet e espaço para GE-Proton e Steam Runtime. Verifique os logs em `~/.local/share/RunnerAuto/Proton` no ambiente XDG padrão. A criação do prefixo não garante compatibilidade de todos os SDKs do port; Larp More Better e Victory Bogdy não são builds Linux nativas, e Victory Bogdy requer AMD Radeon mais AVX2/BMI2/FMA.
