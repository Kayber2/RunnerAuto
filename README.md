<p align="center"><img src="assets/icons/runnerauto.png" width="120" alt="RunnerAuto"></p>
<h1 align="center">RunnerAuto</h1>
<p align="center">Gerenciador open-source de projetos e motores de compatibilidade</p>
<p align="center"><img src="https://img.shields.io/github/v/release/Kayber2/RunnerAuto?color=13A984" alt="Latest release"> <img src="https://img.shields.io/badge/Rust-orange" alt="Rust"> <img src="https://img.shields.io/badge/egui%2Feframe-purple" alt="egui/eframe"> <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-green" alt="MIT"></a></p>
<p align="center"><a href="README.md">Português</a> · <a href="README_EN.md">English</a> · <a href="README_ES.md">Español</a></p>
<p align="center"><a href="https://github.com/Kayber2/RunnerAuto/releases"><img src="https://img.shields.io/badge/RunnerAuto-Download-13F9C0?style=for-the-badge&amp;logo=github&amp;logoColor=black" alt="Baixar RunnerAuto"></a></p>
<p align="center">Windows 10/11 x64 · Linux x86_64 (experimental)</p>
<p align="center"><a href="#perfis-runner">Perfis Runner</a> · <a href="#player">Usuário / Player</a> · <a href="#developer">Desenvolvedor / Dev</a></p>

**RunnerAuto** é um aplicativo desktop desenvolvido em **Rust**, com interface **egui/eframe**. Reúne catálogo de versões, downloads, instalação, atualizações, configuração, gerenciamento de saves, cache e diagnóstico de projetos independentes.

> [!NOTE]
> **Crédito original**
>
> RunnerAuto foi criado originalmente por **Kayber**. Consulte a seção de licença e créditos para informações sobre forks.

## RunnerAuto 1.3.9

O RunnerAuto 1.3.9 inicia Larp More Better e Victory Bogdy diretamente pela linha de comando. Configure a pasta do jogo em Instalados e use a engrenagem do Perfil para editar os presets. No Linux, a execução dos motores Windows via GE-Proton é experimental.

A Home ganhou um carrossel infinito e o catálogo inclui o [StivenLVDK](https://github.com/Stiven0101/StivenLVDK), de Stiven Melo.

> [!WARNING]
> **A versão Linux é experimental e ainda não foi testada em uso real ou em jogo.**

**[PengVIn](https://radicle.network/nodes/iris.radicle.network/rad%3Az2K8fticzSEZb5PF9YDFk2GHY3V3b) 0.3.0** · Equipe PengVIn · [GPL-3.0-or-later](LICENSES/PengVIn.txt) · [Presets](docs/PENGVIN.md)

No Linux x86_64, baixe `RunnerAuto-1.3.9-Linux-r25-x86_64.run` para a pasta Downloads. Abra um terminal nessa pasta (no gerenciador de arquivos, use **Abrir no terminal**) e execute:

```bash
bash RunnerAuto-1.3.9-Linux-r25-x86_64.run
```

Não use `sudo` nem precisa aplicar `chmod`. O instalador cria a entrada no menu de aplicativos e, quando a pasta de área de trabalho está disponível, um atalho com o ícone do RunnerAuto. Para abrir depois, procure **RunnerAuto** no menu ou use o atalho. Em Início, selecione PengVIn e confirme o destino. O assistente prepara o Radicle e vincula o executável após a compilação. Use Perfil → Editor de presets e clique em Aplicar antes de jogar.

Abra **Benchmarks** ao lado de **Instalados** para consultar o **Histórico de desempenho** e o **Ranking**. Selecione o projeto no topo da página. O monitoramento continua em **Hardware**.

A atualização respeita a política do Windows. A verificação de SHA-256 é obrigatória quando há hash disponível. Consulte a documentação de compilação para conferir o instalador.

[Privacidade](PRIVACY.md) · [Segurança](SECURITY.md) · [Guia Linux](docs/BUILD-LINUX.md)


No Windows x64, **Monitorar desempenho** e **Exibir FPS ao vivo** vêm ativados nas novas configurações. As escolhas já salvas são preservadas. A engrenagem permite testar o ETW, reparar o PresentMon offline, exibir FPS ao vivo e ajustar o histórico. Ao encerrar o jogo, consulte a última sessão e o histórico por projeto em `Monitor\FPS`. O painel Hardware exibe apenas medições locais de desempenho. [Métricas e diagnóstico](docs/MONITOR-1.3.4.md).

## RunnerAuto 1.3.3

Em **Instalados**, feche o jogo e clique em **Reparar dependências** no projeto. Durante a partida, use os três botões de pasta para consultar os arquivos. [Versões verificadas e suporte a XeSS-FG](docs/SDK-1.3.3.md).

<a id="perfis-runner"></a>

## Dois perfis, um clique

Na **versão 1.3.3**, **Runner FPS+** e **Runner Qualidade** aparecem no topo do seletor ao lado de **JOGAR** e do painel **Perfil**. A atualização mantém o perfil que você já escolheu.

![Perfis Runner FPS+ e Runner Qualidade no seletor ao lado de Jogar](assets/runnerauto-perfis-runner-mockup.webp)

*Ilustração da estreia dos perfis na versão 1.3.1. O exemplo de 32 para 64 FPS inclui quadros gerados. O desempenho real varia conforme o PC e o projeto.*

**Quer mais fluidez nas ruas movimentadas?** Antes de iniciar o jogo, abra o seletor ao lado de **JOGAR** e escolha **Runner FPS+**. Se preferir uma imagem mais nítida e mais movimento nas ruas, experimente **Runner Qualidade**.

| Perfil | Prioridade | Modo de upscaling | Pedestres e tráfego |
| --- | --- | --- | --- |
| **Runner FPS+** | Mais fluidez | Desempenho | 50% |
| **Runner Qualidade** | Mais detalhes na imagem | Qualidade | 75% |

O **Runner FPS+** já vem selecionado em instalações limpas de projetos compatíveis. Ele reduz a quantidade de pedestres e veículos para aliviar a carga da CPU em cenas movimentadas. O **Runner Qualidade** usa uma resolução interna maior para preservar detalhes da imagem. Ambos mantêm a resolução de saída escolhida.

- **AMD Radeon** usa FSR para upscaling.
- **NVIDIA RTX** usa DLSS para upscaling e ativa o NVIDIA Reflex sem Boost nos dois perfis, quando disponível.

Os dois perfis usam **Series S**, modo janela, limite de **60 FPS** e **geração de quadros 2×** com XeSS ou, quando necessário, FSR. A geração de quadros intercala imagens entre os quadros renderizados pelo jogo para suavizar o movimento.

> [!TIP]
> Compare os dois perfis no mesmo trecho do jogo. Observe a fluidez ao girar a câmera e a nitidez dos detalhes à distância. O resultado depende do hardware, da resolução e do projeto. As densidades da tabela só se aplicam a motores que oferecem esses controles.

### O que mais mudou na 1.3.2

- A **Central de notificações** mostra o nome de cada projeto e a versão disponível para download.
- Em **Preferências → Atalhos**, consulte os comandos do teclado.
- Para atualizar o RunnerAuto no Windows, escolha **Baixar e instalar**. Após a verificação SHA-256, confirme em **Instalar agora**. O aplicativo salva uma cópia das configurações antes de fechar e abrir o instalador.

## Sobre o projeto

O RunnerAuto automatiza tarefas repetitivas de gerenciamento de projetos. Consulta as fontes configuradas de cada projeto e baixa pacotes sob demanda. **Não inclui nem fornece arquivos originais do jogo.** Utilize apenas conteúdo obtido legitimamente e cujo uso seja autorizado pelas licenças e pela legislação aplicável.

- Catálogo de projetos e versões com filtros de sistema operacional e GPU.
- Instalação e atualização de pacotes a partir das fontes configuradas.
- Gerenciamento de diretórios, presets e configurações disponíveis por motor.
- Saves, backups, cache e ferramentas de diagnóstico.
- Interface em português, inglês e espanhol, temas claro/escuro e notificações.

<a id="player"></a>

## Usuário / Player

### 1. Baixar o RunnerAuto

**Não é necessário instalar Rust, Cargo ou compilar o código para jogar.** Na página [Releases do RunnerAuto](https://github.com/Kayber2/RunnerAuto/releases), abra a seção **Assets** da versão estável mais recente.

| Arquivo / plataforma | Tipo | Qual escolher? |
| --- | --- | --- |
| `RunnerAuto-setup-x64.exe` | Instalador | **Recomendado** para a maioria dos jogadores. |
| `RunnerAuto-1.3.9-Linux-r25-x86_64.run` | Instalador Linux por usuário | **Recomendado** no Linux x86_64; cria entrada no menu e atalho na área de trabalho. |
| `RunnerAuto-linux-x86_64-Experimental` | Executável Linux nativo | Alternativa manual/experimental; glibc 2.39 ou superior. |

Baixe apenas **uma** opção. O nome e a versão dos arquivos podem mudar entre releases; confira os assets publicados. A distribuição do executável portátil está temporariamente suspensa para análise de um alerta de antivírus. Não baixe o arquivo automático **Source code** se você só deseja jogar.

#### Linux x86_64 — como executar

Baixe `RunnerAuto-1.3.9-Linux-r25-x86_64.run` em **Assets**. Abra o terminal diretamente na pasta Downloads e execute:

```bash
bash RunnerAuto-1.3.9-Linux-r25-x86_64.run
```

O instalador é executado como usuário comum, sem `sudo` e sem `chmod`. Ele instala o aplicativo em `~/.local/share/runnerauto-app`, registra RunnerAuto no menu de aplicativos e cria `RunnerAuto.desktop` na pasta de área de trabalho configurada pelo sistema. Atalhos existentes criados manualmente são preservados. Para conferir o payload antes da instalação, acrescente `--verify`; para desinstalar, execute o mesmo arquivo com `--uninstall`. Configurações e saves do usuário são preservados.

Compatibilidade prevista (não testada em uso real): Ubuntu 24.04/26.04, Mint 22.x, Debian 13, Fedora recente, Bazzite, Arch e CachyOS atualizados. Requer sessão gráfica X11/Wayland e bibliotecas/drivers compatíveis. Ubuntu 22.04 e Debian 12 não atendem à glibc mínima deste build. SteamOS depende da versão. Consulte o guia Linux. [Guia Linux](docs/BUILD-LINUX.md).

### 2. Instalar e concluir o assistente (Wizard)

1. No Windows, execute o instalador. No Linux, rode o arquivo `.run` com `bash`, conforme os comandos acima.
2. Abra o RunnerAuto. Na primeira execução, o wizard de boas-vindas em duas etapas ajuda a configurar o aplicativo e identifica o idioma do sistema.
3. Selecione a **pasta raiz do jogo original**. Use a busca assistida ou selecione manualmente a pasta que contém `game_scarlett_master.exe`, quando exigido pela integração. Não selecione apenas o executável.
4. Confirme as opções do assistente e conclua. O diretório padrão de gerenciamento é `C:\Games\RunnerAuto` (Windows) ou `~/Games/RunnerAuto` (Linux), alterável em **Preferências → Instalação**. Ele é diferente da pasta do jogo original.

### 3. Escolher um projeto e jogar

1. Na tela **Início**, confira a GPU e o sistema operacional detectados/selecionados.
2. Escolha um dos projetos compatíveis e uma versão disponível no catálogo. Leia os requisitos e as notas de release.
3. Clique em **Instalar**. O RunnerAuto baixa o pacote da fonte configurada, verifica o SHA-256 quando disponível e prepara a instalação. Aguarde a conclusão.
4. Selecione a instalação em **Instalados** ou no catálogo. Confira **Pasta do Game** e escolha um dos [perfis gráficos](#perfis-runner) no seletor ao lado de **JOGAR**.
5. Clique em **JOGAR**. Para encerrar uma sessão gerenciada, use **STOP** quando disponível ou feche o jogo normalmente.

**Pronto!** Não é necessário baixar os quatorze projetos: instale apenas o que for compatível com seu PC.

### Demonstrações do RunnerAuto

Gravações reais da interface em português, editadas para demonstração.

**Apresentação do aplicativo**

Explore o catálogo, a biblioteca local e as preferências.

<p align="center"><img src="assets/demo.gif" width="100%" alt="Apresentação do aplicativo"></p>

<details>
<summary><strong>Importar save</strong></summary>

Abra Instalados, escolha Salvar → Importar save, selecione a pasta e confirme. Faça um backup antes de importar.

<p align="center"><img src="assets/import-save.gif" width="100%" alt="Importar save"></p>

</details>

<details>
<summary><strong>Presets inteligentes</strong></summary>

Você também pode trocar de perfil pelo painel **Perfil**. A animação ilustra o seletor de uma versão anterior. Na versão 1.3.1, **Runner FPS+** substitui **Sport** e **Normal** passa a se chamar **Equilibrado**.

<p align="center"><img src="assets/smart-presets.gif" width="100%" alt="Presets inteligentes"></p>

</details>


### Requisitos e compatibilidade

- **Windows 10/11 x64**: plataforma principal. O instalador mostrado é para Windows.
- **Linux**: suporte parcial; LarpCity tem caminho específico, sujeito à versão e às dependências. Não há garantia de funcionamento de todos os projetos, recursos de bandeja ou instaladores no Linux.
- Internet para consultar catálogos, baixar pacotes e verificar atualizações; instalações e configurações locais permanecem acessíveis offline, conforme a integração.
- Cópia legítima do jogo, espaço em disco e GPU/CPU compatíveis com o projeto escolhido.

### Recursos

| Recurso | O que oferece ao jogador |
| --- | --- |
| Catálogo com 14 projetos | Seleção por GPU/SO, releases principais e experimentais. |
| Smart Filters | Filtros de VRAM, RAM, perfil do PC e requisitos de hardware. |
| Smart Performance Profiles | **Runner FPS+**, **Runner Qualidade**, Padrão, Performance, Equilibrado, Quality e Personalizado. **Performance** seleciona Series S e restaura os ajustes gráficos originais do motor. |
| Smart Game Mode | Ativado por padrão; projetado para reduzir o trabalho do launcher durante o jogo, sem prometer ganho de FPS ou economia fixa de RAM. |
| Modo Lateral Inteligente | Encaixe lateral experimental no Windows (Smart Edge Docking), desativado por padrão. A janela pode ser revelada pela borda da tela. |
| Comportamento da janela | Minimização ao iniciar ou fechar; a bandeja usa minimização nativa do Windows, com restauração pela bandeja e fallback para a barra de tarefas. O usuário confirmou CPU de 0% no cenário testado; não é garantia universal. |
| Biblioteca local | Gerenciar instalações, atualizações, presets, saves, backups, cache e armazenamento. |
| Integridade SHA-256 | Validação automática de pacotes quando a fonte disponibiliza hash verificável. |
| Modo offline | Acesso a instalações e configurações locais sem bloquear a interface por falta de internet. |
| Interface | Português, inglês e espanhol; temas claro/escuro, notificações e diagnóstico. |
| Rollback (experimental) | Histórico de versões com restauração de cópias locais na família Larp e ativação de versões locais compatíveis nos seis projetos externos. |
| Presets portáveis | Importação e exportação JSON individual ou em conjunto para adaptadores compatíveis. |
| Atualização do RunnerAuto | Consulta de versões do próprio aplicativo e preparação de instaladores Windows elegíveis com verificação de integridade. |
| Monitor de desempenho | FPS ao vivo, resultados de sessões e memória amostrada no Windows x64. |

Os modos inteligentes dependem do motor e da plataforma. Os ajustes recentes são descritos conforme a documentação e o histórico de implementação; não representam certificação de desempenho nem testes completos de todos os ambientes.



### Gerenciamento e recuperação

- Recuperação de saves entre releases com seleção por data e hora; escolha independente entre reutilizar o cache anterior e iniciar com cache limpo nos quatorze projetos. As cópias existentes são preservadas; a compatibilidade entre versões depende do jogo.
- Verificação de snapshots antes de jogar, a cada cinco minutos durante a sessão e ao terminar; dados inalterados não geram novas cópias. Resultados em `save-backup.log`.
- Backups separados em `Backup/Save` e `Backup/Preset`, por GPU, projeto e release; migração sem mesclar snapshots conflitantes.
- Armazenamento ordenado por espaço utilizado, com categorias Cache, Game Cache, Data, Project, Logs, Download e Backup.
- Biblioteca local com arte e logotipo dos projetos, pesquisa por nome (Ctrl+F), seleção preservada entre pesquisas, seleção coletiva dos resultados visíveis e ações de presets portáveis na barra de ferramentas; caminho do jogo alinhado ao botão de pasta.
- Para recuperar os últimos ajustes manuais, selecione **Personalizado** no cabeçalho ou no painel **Perfil**. Atualizações preservam a escolha salva. Sherex AMD recebe a escala de renderização selecionada.
- Seletor de gerador de quadros na família Larp; opções 2x, 3x e 4x após seleção explícita do gerador. Automático limpa o multiplicador manual; trocar multiplicador preserva o gerador. Motores podem ignorar ou limitar solicitações não suportadas. Registro do gerador e multiplicador solicitados no log de execução.
- Limite experimental de 120 FPS em VODKA, Sherex AMD, KOVAK e SHADDER; Padrão redefine ajustes gráficos gerenciados, incluindo upscaler e gerador. Sherex AMD recebe ajustes de geração de quadros separados do upscaling.
- Verificação de releases estáveis na inicialização e acesso ao atualizador pela notificação; refinamento da detecção RTX, filtragem gráfica e fade do carrossel com ou sem fundo personalizado, usando gradientes curvos até a borda de recorte.

### Projetos disponíveis

| Projeto | Compatibilidade indicativa |
| --- | --- |
| [LarpCity](https://git.larpcity.xyz/larpcity/larp) | AMD / NVIDIA; plataformas conforme as releases. |
| [LarpCity Neo](https://git.larpcity.xyz/larpcity/larpcity-neo) | AMD / NVIDIA conforme pacote; experimental. |
| [Larp Zer0 AMD](https://github.com/Gatewayzero/larp-zer0-amd/releases) | Windows x64 · AVX2 · Radeon RDNA 2–4 / NVIDIA |
| [Larp AMD](https://git.gtahub.st/github/iceboerg00--larp-amd) | AMD Radeon. |
| [MiniXS](https://git.gtahub.st/github/Androtim--MiniVI) | Windows x64 · AMD / NVIDIA. |
| [VODKA](https://github.com/skuza-oss/vodka) | Windows x64 · NVIDIA RTX e CPU AVX2; outros caminhos são experimentais/não confirmados. |
| [VODKA RDNA](https://git.gtahub.st/github/VGLALALA--vodka-rdna/releases) | Windows x64 · AMD Radeon RDNA2+ · AVX2 |
| [Sherex AMD](https://github.com/lyrio4148-code/Sherex-AMD) | Windows x64 · AMD Radeon. |
| [JAXE](https://git.gtahub.st/MrEikka/jaxe) | Windows · AMD Radeon, RDNA2+ conforme requisitos. |
| [Project-Kovak](https://git.gtahub.st/github/wagnur--Project-Kovak) | Windows x64 · NVIDIA / AMD; Radeon experimental. |
| [Radeon City](https://github.com/Motatech2009/RadeonCity/releases) | Windows x64 · AMD Radeon |
| [Clancy](https://github.com/ka1qux/clancy-larp/releases) | Windows x64 · AMD / NVIDIA / Intel Arc |
| [StivenLVDK](https://github.com/Stiven0101/StivenLVDK) | Windows x64 · NVIDIA RTX / AMD experimental |
| [PengVIn](https://radicle.network/nodes/iris.radicle.network/rad%3Az2K8fticzSEZb5PF9YDFk2GHY3V3b) | Linux x86_64 · TOML |
| [SHADDER](https://github.com/shadder6/SHADDER) | Windows x64 · AMD / NVIDIA, conforme release. |

A disponibilidade de cada pacote, tecnologia de upscaling e função gráfica depende da versão do motor, GPU e drivers. Consulte [Projetos e compatibilidade](docs/PORTS-E-COMPATIBILIDADE.md).

### Ajuda rápida

- **Catálogo indisponível:** verifique a internet ou a fonte upstream; use a biblioteca local offline.
- **Jogo não encontrado:** revise **Pasta do Game** e selecione a pasta raiz correta.
- **GPU incompatível:** escolha outro projeto ou release compatível; não force a instalação.
- **SHA-256 divergente:** não ignore o erro; interrompa a instalação e confira a fonte e o hash publicado antes de tentar novamente. Sem hash publicado, o app avisa e não atribui selo de verificação.
- **Problemas ao iniciar:** consulte Ajuda/Diagnóstico e os logs, ou abra uma [Issue](https://github.com/Kayber2/RunnerAuto/issues) com os detalhes, sem dados pessoais.

[Guia de uso](docs/GUIA-DE-USO.md) · [Instalação e primeiros passos](docs/INSTALACAO-E-PRIMEIROS-PASSOS.md) · [Solução de problemas](docs/SOLUCAO-DE-PROBLEMAS.md)

---

<a id="developer"></a>

## Desenvolvedor / Dev

### Arquitetura e engenharia

O núcleo compartilhado coordena registro de projetos, descoberta de releases, detecção de instalações, validação inicial de destino e distribuição de tarefas de instalação. Downloads, integridade e extração utilizam serviços comuns. Os adaptadores preservam SDKs, runtimes, configuração e execução específicos. Os quatorze projetos compartilham a coluna Versões e a lista de instalações.

![Arquitetura do sistema RunnerAuto](assets/SystemArchitectureEngineering-v1.0-pt.webp)

![Restauração pelo histórico de versões](assets/workflow-v1.0-pt.webp)

As duas figuras são representações conceituais da arquitetura 1.0.0; rollback da família Larp e encaixe lateral Windows são experimentais.

### Compilar a partir do código-fonte

Instale Rust estável, Cargo e Visual Studio Build Tools com C++/MSVC no Windows. Clone ou baixe o código-fonte e execute na raiz do projeto:

```bash
cargo check --locked
cargo test --locked
cargo build --release --locked --bin runnerauto
```

| Script | Finalidade |
| --- | --- |
| `build_windows.bat` | Preparar executável Release. |
| `build_installers_windows.bat` | Gerar instaladores conforme `packager.json`. |
| `cargo check-SHA-256.bat` | Executar verificações de compilação, integridade e migração da preferência SHA-256. |

Para Linux x86_64, execute `bash build_linux.sh --install-deps` (Ubuntu/Debian) e `bash build_linux.sh`. O build gera o executável nativo e o instalador `.run` em `dist/linux/`. No Windows 10/11 com WSL2, use `build_linux.bat --install-deps` e `build_linux.bat` com WSL2 e Rust instalado dentro do Linux. Veja o [guia de compilação Linux](docs/BUILD-LINUX.md). O suporte continua experimental, sem garantia de paridade com Windows.

### Organização e integridade

- Instalações Windows: `C:\Games\RunnerAuto\Ports\AMD` e `C:\Games\RunnerAuto\Ports\NVIDIA` quando aplicável; presets, saves, cache e logs são mantidos conforme a integração.
- Verificação SHA-256 obrigatória quando disponível: compara o digest publicado antes da extração, quando disponível. Divergência bloqueia a instalação; ausência de hash gera aviso e instalação sem selo.
- A comparação bem-sucedida gera `runnerauto-integrity.json`. O recibo comprova a comparação no momento da instalação, não monitora alterações posteriores. Desativar a preferência ignora essa comparação.
- Núcleo compartilhado e adaptadores de motores: SDKs, dependências e execução específica permanecem sujeitos aos requisitos upstream. Presets e recursos não são necessariamente equivalentes entre motores.
- O Smart Game Mode reduz trabalho em segundo plano e libera recursos gráficos recriáveis após cinco segundos de ocultação contínua durante uma sessão. A correção da bandeja evita o caminho de janela invisível do eframe 0.29.1 usando minimização nativa. Um teste do autor confirmou CPU de 0% na bandeja; não há benchmark controlado nem garantia de RAM/CPU para todos os sistemas.

### Documentação, testes e contribuição

[FEATURES — Português](FEATURES.md) · [English](FEATURES_EN.md) · [Español](FEATURES_ES.md) · [Contribuir](CONTRIBUTING.md) · [SHA-256](docs/INTEGRIDADE-SHA256-E-APOIO.md) · [Créditos dos projetos](LICENSES/PORTS-AUTORES.md)

#### Documentação complementar

**Recursos e desempenho** — [Perfis inteligentes](docs/SMART-PERFORMANCE-PROFILES.md) · [Smart Game Mode](docs/SMART-GAME-MODE.md) · [Modo lateral inteligente](docs/SMART-GAME-MODE.md) · [Rollback experimental](docs/GUIA-DE-USO.md) · [Presets portáveis](docs/PRESETS-PORTAVEIS.md) · [Monitor de desempenho](docs/MONITOR-1.3.4.md) · [Desempenho](docs/DESEMPENHO.md) · [Diagnóstico da bandeja](docs/DIAGNOSTICOS.md)

**Desenvolvimento e publicação** — [Índice de documentação](docs/README.md) · [Arquitetura e integração](docs/ARCHITECTURE.md) · [Idiomas](docs/ARCHITECTURE.md) · [Instruções para agentes](AGENTS.md) · [Segurança](SECURITY.md) · [Histórico de versões](CHANGELOG.md) · [Licenças de terceiros](LICENSES/README.md) · [Aviso legal completo](AVISO-LEGAL.md) · [Releases](https://github.com/Kayber2/RunnerAuto/releases) · [Issues](https://github.com/Kayber2/RunnerAuto/issues)

Para contribuir, faça um fork, crie uma branch, execute os testes, descreva as mudanças e abra um pull request. Ao alterar strings, atualize os três idiomas e a documentação correspondente. Preserve a compatibilidade das instalações existentes e teste a seleção por GPU, modo offline, downloads, integridade, presets, saves e ciclo de abertura/minimização/encerramento. Não inclua arquivos originais do jogo, segredos ou binários de terceiros sem autorização.

### Open source, autor e créditos

- [PengVIn](https://radicle.network/nodes/iris.radicle.network/rad%3Az2K8fticzSEZb5PF9YDFk2GHY3V3b) — **Equipe PengVIn** · [GPL-3.0-or-later](LICENSES/PengVIn.txt)
- [StivenLVDK](https://github.com/Stiven0101/StivenLVDK) — **Stiven Melo** ([Stiven0101](https://github.com/Stiven0101)) · [GPL-3.0](LICENSES/StivenLVDK.txt) · [Releases](https://github.com/Stiven0101/StivenLVDK/releases)

O código próprio do RunnerAuto é distribuído sob a licença **MIT**. O autor original é **Kayber**.

<a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-13A984" height="80" alt="Licença MIT"></a>

> [!NOTE]
> **Atribuição para forks e modificações**
>
> Solicita-se, como reconhecimento voluntário, que versões modificadas preservem a frase **“RunnerAuto — criado originalmente por Kayber”**, identifiquem novos contribuidores e descrevam suas alterações. Esse pedido não acrescenta condições à licença MIT. A licença exige a preservação do aviso de copyright e do texto de permissão em cópias ou partes substanciais do software. Consulte o arquivo `LICENSE`.

A licença MIT do RunnerAuto aplica-se ao código próprio disponibilizado sob essa licença. Componentes, dependências, projetos, jogos, marcas e outros materiais de terceiros estão sujeitos aos respectivos direitos, licenças e termos. A presença no catálogo não representa autorização de redistribuição, aprovação ou parceria. Preserve os avisos de terceiros aplicáveis.

### ☕ Apoie o projeto

O RunnerAuto é um projeto independente e de código aberto. Contribuições voluntárias ajudam a manter o código e a infraestrutura.

<p align="center"><a href="https://ko-fi.com/runnerauto"><img src="https://img.shields.io/badge/Ko--fi-Apoiar%20via%20Ko--fi-FF5E5B?style=for-the-badge&amp;logo=ko-fi&amp;logoColor=white" height="42" alt="Apoiar via Ko-fi"></a></p>
<p align="center"><sub>O apoio não constitui compra de jogos, projetos, acesso exclusivo ou garantia de suporte, atualizações ou serviços.</sub></p>

**Aviso legal e limites de responsabilidade:** RunnerAuto é um projeto independente, sem afiliação, patrocínio ou endosso da Rockstar Games ou Take-Two Interactive. Nomes e marcas de terceiros pertencem aos respectivos titulares. O software é disponibilizado no estado em que se encontra, nos termos da licença aplicável, sem garantias adicionais e respeitados os direitos obrigatórios previstos em lei. A compatibilidade, disponibilidade e desempenho variam conforme os projetos e o ambiente. Verifique as licenças e os termos aplicáveis antes de baixar ou executar conteúdo de terceiros. A verificação SHA-256 não comprova ausência de malware, autenticidade independente ou autorização jurídica do pacote. Relatos fundamentados sobre direitos de terceiros podem ser encaminhados pelo canal de contato do repositório, sem publicar informações pessoais ou material protegido.


[Guia de compilação e referência](docs/BUILD-REFERENCE-PT.md)
