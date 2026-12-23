> Referência histórica preservada do README anterior. Para funcionalidades atuais, consulte [FEATURES](../FEATURES.md).

## Preparar dependencias no Windows

Na raiz do projeto, execute **`instalar_dependencias.bat`** (duplo clique). O script verifica/instala Rust + Cargo (target MSVC), Visual Studio Build Tools com C++/Windows SDK e Python para auditorias; depois baixa as crates do `Cargo.lock` com `cargo fetch --locked`. Necessita internet, `winget` (App Installer) e pode solicitar elevacao de administrador. Para instalar tambem o `cargo-packager` usado em NSIS/MSI, execute `instalar_dependencias.bat -WithPackager` em um terminal. O log fica em `install_dependencies.log`. Depois execute `build_windows.bat`. Se o instalador solicitar reinicio, reinicie o Windows e execute novamente. O script nao instala jogos, projetos ou bibliotecas de drivers de GPU.

# RunnerAuto 1.3.0

**Autor original:** Kayber  
**Licença do código próprio:** MIT  
**Plataforma principal:** Windows 10/11 x64 · interface também preparada para Linux, com suporte variável conforme o projeto.

**Repositório oficial:** [github.com/Kayber2/RunnerAuto](https://github.com/Kayber2/RunnerAuto) · [Releases](https://github.com/Kayber2/RunnerAuto/releases) · [Issues](https://github.com/Kayber2/RunnerAuto/issues)

O **RunnerAuto** é um aplicativo desktop de código aberto para consultar, instalar e organizar projetos e motores de compatibilidade de jogos no Windows. Desenvolvido em **Rust** com **egui/eframe**, ele reúne catálogo de versões, instalação, atualização, configuração, gerenciamento de saves, cache, diagnóstico e execução dos projetos compatíveis.

O RunnerAuto não inclui nem fornece arquivos originais do jogo. Os projetos são independentes e obtidos sob demanda em seus repositórios oficiais. Cada projeto externo conserva seus próprios autores, marcas, avisos e licenças.

> **Crédito:** RunnerAuto foi criado originalmente por **Kayber**. Forks e modificações devem manter o crédito ao autor original, preservar o arquivo `LICENSE` e indicar claramente quais alterações foram feitas. Consulte [Open source, créditos e forks](OPEN-SOURCE-E-CREDITOS.md).

## Índice

- [Instalar a versão pronta](#instalar-a-versão-pronta)
- [Compilar a partir do código-fonte](#compilar-a-partir-do-código-fonte)
- [Como usar](#como-usar)
- [Validação automática SHA-256](#validação-automática-sha-256)
- [Projetos integrados e compatibilidade](#projetos-integrados-e-compatibilidade)
- [Pacotes JSON de múltiplos projetos](#pacotes-json-de-múltiplos-projetos)
- [Ajuda e solução de problemas](#ajuda-e-solução-de-problemas)
- [Open source, licença e créditos](#open-source-licença-e-créditos)
- [Documentação adicional](#documentação-adicional)

## Instalar a versão pronta

1. Na página do repositório GitHub, abra a aba **Releases**.
2. Baixe o pacote portátil ou instalador da versão publicada.
3. Se o arquivo vier compactado, extraia todo o conteúdo para uma pasta local.
4. Execute `RunnerAuto.exe`.
5. Na primeira execução, permita a conexão à internet para consultar versões e baixar os pacotes oficiais.

O aplicativo é portátil e não exige uma instalação tradicional quando distribuído como ZIP. A pasta padrão de gerenciamento é `C:\Games\RunnerAuto`. O usuário pode alterá-la em **Preferências → Instalação**.

**Requisito:** tenha uma cópia legítima do jogo instalada. O RunnerAuto não baixa, instala, modifica nem distribui os arquivos originais do jogo.

## Identidade visual

O cabeçalho, a página Sobre e os ícones do Windows compartilham o mesmo monograma RA esmeralda. A assinatura `RunnerAuto` usa Poppins Bold Italic, incluída no projeto e licenciada sob SIL OFL 1.1. A direção Exo 2 foi aprovada para uma futura atualização tipográfica, mas essa fonte não veio no arquivo de projeto recebido e não foi embutida nesta versão. Consulte [créditos e tipografia](OPEN-SOURCE-E-CREDITOS.md).

## Compilar a partir do código-fonte

### Windows 10/11 x64

Requisitos:

- Rust estável e Cargo;
- toolchain MSVC do Visual Studio Build Tools com componentes de compilação C++;
- conexão com a internet na primeira compilação, para baixar crates e dependências.

Instale Rust pelo site oficial: <https://www.rust-lang.org/tools/install>. Depois:

```powershell
# Verificar dependências e compilar em modo desenvolvimento
cargo metadata --format-version 1
cargo check --locked

# Executar a bateria de testes
cargo test --locked

# Compilar o executável Release
cargo build --release --locked --bin runnerauto
```

Também estão disponíveis scripts para Windows:

- `build_windows.bat`: compila a versão Release e copia o executável para `dist\`;
- `build_installers_windows.bat`: cria os instaladores configurados em `packager.json`;
- `cargo check-SHA-256.bat`: executa `cargo check`, 10 testes de integridade e 2 testes de persistência da preferência SHA-256. O relatório é gravado em `check_sha256.log`.

### Linux

É necessário Rust estável/Cargo e bibliotecas de desenvolvimento para a interface gráfica. Em Debian/Ubuntu, comece com:

```bash
sudo apt update
sudo apt install build-essential pkg-config libx11-dev libxkbcommon-dev libwayland-dev
cargo build --release --locked
```


## Como usar

1. Abra o RunnerAuto e aguarde a consulta inicial do catálogo.
2. Confira o sistema operacional e a GPU detectados.
3. Selecione um projeto na galeria.
4. Escolha uma versão compatível e clique em **Instalar**. O catálogo filtra pacotes de acordo com o sistema e a GPU detectados.
5. Acompanhe o download e a instalação no painel de progresso. Se não houver checksum oficial, o app mostrará um aviso e não exibirá o selo de integridade.
6. Abra **Instalados** para gerenciar a instalação. Para os projetos que exigem a pasta do jogo, use **Pasta do Game** e selecione a pasta que contém `game_scarlett_master.exe`.
7. Configure o perfil e as opções compatíveis com o projeto. Use **JOGAR** quando a integração de execução estiver disponível.
8. Para remover um projeto, use **Desinstalar**. Quando a opção estiver disponível, preserve um backup dos saves antes da remoção.

### Preferências importantes

- **Comportamento → Validação automática SHA-256:** ativada por padrão. Quando ligada, calcula e compara o hash quando o projeto fornece um checksum oficial. Se o projeto não disponibilizar hash, o RunnerAuto informa durante a instalação e continua sem selo de verificação. Se o hash publicado não corresponder ao arquivo, a instalação é abortada. Desativar a opção ignora a comparação e deixa a instalação sem selo.
- **Notificações:** permite ativar o aviso sonoro de conclusão.
- **Aparência:** alterna entre tema escuro e claro.
- **Idioma:** Auto, Português (Brasil), English (EUA), Español (España), 中文普通话, 日本語, Italiano, Deutsch, English (UK), Français, Português (Portugal), 한국어, Español (Argentina), Русский, العربية, ไทย, Bahasa Indonesia, हिन्दी, Português (Macau/Ásia), Nederlands e Español (México).
- **Instalação:** permite escolher a pasta onde os projetos e downloads serão organizados.

### Idiomas e documentação

A documentação do projeto é mantida em português brasileiro e inglês. A interface oferece apenas português brasileiro, inglês americano e espanhol da Espanha.

Upscaling e Frame Generation na coluna PERFIL dependem da GPU: veja [DLSS e Frame Generation](DLSS-E-FRAME-GENERATION.md).

## Validação automática SHA-256

A preferência fica em **Preferências → Comportamento → Validação automática SHA-256** e vem ativada por padrão, inclusive em configurações existentes que ainda não tenham esse campo salvo.

Quando ativada:

1. O RunnerAuto procura o digest SHA-256 publicado pela API oficial da release ou um arquivo de checksum/manifesto anexado à mesma release.
2. Calcula o SHA-256 do arquivo baixado em blocos de 1 MiB, em uma thread de trabalho.
3. Compara o hash calculado com o valor oficial.
4. Se forem iguais, registra `runnerauto-integrity.json` na instalação e permite a extração.
5. Se forem diferentes, bloqueia a instalação e remove o arquivo baixado inválido.
6. Se não houver SHA-256 oficial verificável, mostra um aviso durante a instalação, registra a ocorrência na central de notificações e continua sem gerar recibo/selo de integridade.

Em importações manuais, o aplicativo também procura arquivos adjacentes como `<arquivo>.sha256` e manifestos comuns. Se não houver checksum local, informa e conclui a importação sem selo. Hash divergente sempre bloqueia a instalação quando a validação está ativada.

Desativar a preferência permite ignorar a comparação; pacotes instalados assim não recebem o selo **SHA-256 verificado**. O recibo comprova a verificação do pacote de origem no momento da instalação — não é um monitoramento contínuo de alterações nos arquivos depois da extração.

O script `cargo check-SHA-256.bat` é uma ferramenta de desenvolvimento/teste. Usuários finais não precisam executá-lo para instalar projetos.

## Projetos integrados e compatibilidade

| Projeto | Compatibilidade desta integração | Observação |
|---|---|---|
| LarpCity | Pacotes oficiais para AMD/NVIDIA e variantes por sistema quando publicadas | Projeto principal; consulte a release para identificar o pacote compatível. |
| LarpCity Neo | Experimental; pacotes Windows AMD/NVIDIA quando publicados | Instalação separada do LarpCity principal; use com expectativa de bugs. |
| [Larp Zer0 AMD](https://github.com/Gatewayzero/larp-zer0-amd) | Windows x64 · AVX2 · Radeon RDNA 2–4 / NVIDIA | Gatewayzero · Series S/X |
| LARP AMD | Projeto voltado a AMD Radeon | Use apenas pacotes e versões publicados pelo upstream. |
| MiniXS | Windows x64 · AMD e NVIDIA | O RunnerAuto consulta as releases oficiais e baixa automaticamente o asset `MiniXS.exe`; o MiniXS-Launcher é oferecido apenas como link complementar, não como runtime. |
| VODKA | Windows x64 · NVIDIA ou AMD Radeon RDNA2+ experimental · CPU AVX2 | Usa o asset oficial `vodka-win64.zip`. O RunnerAuto aplica FPS e escolhe DLSS em NVIDIA ou FSR em AMD no `settings.ini`. O suporte Radeon é experimental e o catálogo AMD mostra somente releases estáveis v0.7.0+. Consulte [Integração VODKA](VODKA-INTEGRATION.md). |
| [VODKA RDNA](https://git.gtahub.st/github/VGLALALA--vodka-rdna/releases) | Windows x64 · AMD Radeon RDNA2+ · AVX2 |
| Sherex AMD | Windows x64 · AMD Radeon | Mantém os scripts e componentes distribuídos pelo upstream. |
| JAXE | Windows · AMD Radeon RX 6000 ou mais recente | Release oficial do Forgejo; inicia por CLI. |
| Project-Kovak | Windows x64 · NVIDIA · AMD Radeon experimental | Instala `kovak-win64.zip` e usa `kovak.exe` pelo adaptador do RunnerAuto; não abre `kovak-launcher.exe`. |
| [Radeon City](https://github.com/Motatech2009/RadeonCity/releases) | Windows x64 · AMD Radeon |
| [Clancy](https://github.com/ka1qux/clancy-larp/releases) | Windows x64 · AMD / NVIDIA / Intel Arc |
| SHADDER v10.0 | Windows x64 · AMD e NVIDIA | Instala `SHADDER-v10.0-Windows.zip` e usa `shadder-v10-engine.exe`; não abre `Shadder.exe`. Os presets avançados continuam no menu F10 em jogo. |


A compatibilidade pode mudar conforme os upstreams publiquem novas versões. Consulte as notas da release e os documentos específicos em `docs/` antes de usar um pacote experimental.

### Pacotes JSON de múltiplos projetos

Em **Instalados**, marque os projetos desejados e use **Exportar JSON** para criar um pacote único. **Importar JSON** valida o pacote inteiro, mostra quais instalações correspondem exatamente por ID, release e GPU e pede confirmação antes de aplicar qualquer preset. O pacote não inclui executáveis, saves, caminhos locais nem arquivos do jogo. Configurações mantidas exclusivamente pelo launcher oficial são identificadas, mas não alteradas. Consulte [Pacotes JSON da Biblioteca Local](PACOTES-PORTS-JSON.md).


## Ajuda e solução de problemas

- **Download ou catálogo não carrega:** confira a conexão, tente atualizar as versões e verifique se o repositório upstream continua público.
- **Aviso de SHA-256 ausente:** o upstream não forneceu um checksum oficial utilizável. A instalação continua sem selo. Baixe apenas de uma fonte oficial e avalie se deseja prosseguir.
- **Falha de SHA-256:** o arquivo calculado não corresponde ao hash publicado. Não tente forçar a instalação; remova o download e tente novamente a partir da release oficial.
- **Jogo não encontrado:** em Instalados, configure **Pasta do Game** para a pasta que contém `game_scarlett_master.exe`.
- **Projeto incompatível:** confirme GPU, sistema operacional, arquitetura e requisitos específicos (VODKA exige AVX2; Radeon RDNA2+ é experimental e requer release estável v0.7.0 ou posterior).
- **Repositório removido/indisponível:** aguarde uma publicação oficial ou consulte o mantenedor do projeto. O RunnerAuto não cria mirrors nem redistribui arquivos removidos.

Use a central **Ajuda/Diagnóstico** do aplicativo para consultar códigos de erro, detalhes técnicos e exportar um diagnóstico. Consulte também [Solução de problemas](SOLUCAO-DE-PROBLEMAS.md).

## Open source, licença e créditos

O código original do **RunnerAuto** é distribuído sob a licença **MIT**, cujo aviso de copyright e texto de permissão devem acompanhar cópias ou partes substanciais do software. O autor original é **Kayber**.

Para forks e modificações, o projeto solicita que:

1. seja mantida a atribuição **“RunnerAuto — criado originalmente por Kayber”**;
2. o arquivo `LICENSE` original seja preservado;
3. alterações e novos contribuidores sejam identificados separadamente, sem substituir o crédito original;
4. as marcas, licenças, avisos e créditos dos projetos e bibliotecas de terceiros permaneçam intactos.


**Não afiliação:** RunnerAuto não é afiliado, endossado ou autorizado pela Rockstar Games ou Take-Two Interactive. O usuário deve possuir legalmente os arquivos do jogo.

## Documentação adicional

- [Guia de instalação e primeiros passos](INSTALACAO-E-PRIMEIROS-PASSOS.md)
- [Guia completo de uso](GUIA-DE-USO.md)
- [Projetos e compatibilidade](PORTS-E-COMPATIBILIDADE.md)
- [Integridade e SHA-256](INTEGRIDADE-SHA256-E-APOIO.md)
- [Solução de problemas](SOLUCAO-DE-PROBLEMAS.md)
- [Open source, créditos e forks](OPEN-SOURCE-E-CREDITOS.md)
- [Distribuição open-source e checklist de release](DISTRIBUICAO-OPENSOURCE.md)
- [Diagnósticos e códigos de erro](DIAGNOSTICOS.md)
- [Desempenho e modo de baixo consumo](DESEMPENHO.md)
- [Referências de benchmark](BENCHMARKS.md)
- [Créditos dos projetos externos](../LICENSES/PORTS-AUTORES.md)

## Apoie o projeto

O RunnerAuto é um projeto independente e de código aberto. Contribuições voluntárias ajudam a manter o código e a infraestrutura. [Apoiar via Ko-fi](https://ko-fi.com/runnerauto). O apoio é opcional e não dá acesso a funções exclusivas, arquivos de jogos ou projetos pagos.


## Recuperação de sessão e botão PARAR

A Biblioteca Local identifica os estados **USAR**, **JOGAR**, **EXECUTANDO** e **EM USO**. Durante a inicialização e o encerramento, os comandos duplicados ficam bloqueados; quando o processo termina ou o launcher falha, o RunnerAuto reconcilia os PIDs e libera uma nova tentativa sem exigir reiniciar a interface. O botão **PARAR** encerra a árvore de processos detectada, procura processos adicionais no diretório do jogo por uma janela limitada e confirma a saída em segundo plano, sem congelar a interface.

## Cache e saves dos motores externos

Na Biblioteca Local, **JAXE** e **Sherex AMD** possuem ações para limpar caches e importar/exportar saves. O estado de exportação considera tanto `saves` quanto `storage`, pois algumas builds gravam dados em apenas uma dessas pastas. O JAXE usa os diretórios de dados/cache configurados pelo RunnerAuto; o Sherex procura primeiro os perfis existentes em `%LOCALAPPDATA%\sherex-amd` para evitar criar um perfil vazio paralelo.

## MiniXS — runtime Direct3D 12

Durante a instalação e antes de iniciar, o RunnerAuto verifica `D3D12\D3D12Core.dll` ao lado do `MiniXS.exe`. Se estiver ausente ou vazio, executa `MiniXS.exe get-d3d12`, tenta a forma com `--dir` como fallback, procura o DLL criado dentro do pacote e valida novamente o arquivo. O detalhe das tentativas fica em `logs\runtime-setup.log`.




## Presets portáveis

Consulte [docs/PRESETS-PORTAVEIS.md](PRESETS-PORTAVEIS.md) para o formato JSON, validação de identidade e backups de importação.


## Idiomas da documentação

A documentação do projeto é mantida em português brasileiro e inglês. O espanhol está disponível na interface.

## Idiomas do aplicativo

RunnerAuto oferece português brasileiro (`pt-BR`), inglês americano (`en-US`) e espanhol da Espanha (`es-ES`), além da seleção automática pelo idioma de exibição do sistema. Outros idiomas usam inglês americano; variantes de português e espanhol usam a respectiva língua-base. A localização funciona offline. Preferências antigas são migradas sem apagar outras configurações.

Os catálogos são validados na compilação Rust. Use `python scripts/i18n_validate.py --strict` e `python scripts/audit_requested_localization.py --strict` para verificar alterações. Consulte `AGENTS.md` e `docs/ARCHITECTURE.md`.
