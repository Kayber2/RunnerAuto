# Créditos, autores e linhagem dos projetos/recomps gerenciados

**RunnerAuto:** 1.3.9
**Revisão das fontes públicas:** 23 de dezembro de 2026


> **Importante:** um inventário de créditos não substitui os arquivos `LICENSE`, `NOTICE`, `THIRD-PARTY-NOTICES.md`, `COPYING` ou avisos que acompanham o commit/release exato. Sempre preserve e distribua esses documentos conforme o pacote upstream. Quando o README encaminhar para um NOTICE com atribuição por commit/PR, consulte a versão específica para a relação integral.

## 1. LarpCity — principal

- Projeto/repositório: <https://github.com/larpcity/larp>
- README de créditos: <https://github.com/larpcity/larp/blob/main/README.md#credits-contributors--license>
- Licença informada pelo upstream: GNU GPL-3.0-or-later. O upstream também reconhece XCL como referência comportamental sob GPL-2.0-only; isso não altera a licença principal do LarpCity.

### Fundações e projetos-base reconhecidos

- **CNF** — base original `larp`, identificada pelo upstream pelo commit `1c2a608`.
- **VIctory** — Marvisak e colaboradores; base da camada de compatibilidade Xbox Series.
- **Darner** — TrustNo1 e colaboradores; trabalho reconhecido em HID DualSense, prompts de controle, perfil NVIDIA, HDR10, exposição, correções AMD `amdxc64`, áudio de telefone, câmera por mouse e suporte de controle Z-ROX.
- **XCL** — ivall e colaboradores; referência comportamental.

### Colaboradores e mantenedores destacados pelo README do LarpCity

- **Revisão principal, GPU, shaders, memória e estabilidade:** `vanya890`, `ZerefDragnee1l`, `Kal0s-design`, `weidana678-star`, `snakeed`, `erdtreefaithful`, `yyc160`, `kadiratesdev`, `ambrosia-works`, `Lakanya`, `smacket-dev`, `prikhi`, `SteamEngineAmur`, `ExzoTikStyle`, `unluckiestly`, `mikakod`, `az1111mb`, `HolyRoses`, `DriifterSelf`, `Logan1h`, `iws322112`, `rtho782`, `kirksw`, `talfour`, `Sans0001010`, `Bud-Open` e **Mitto** (desenho de residência de hot PSO em `drawn-pipelines.txt`).
- **Depuração AMD RDNA, Live-Quads e forks comunitários:** `Dyll-Dot`, `Skilletz-ttv`, `Spo7ty`, `iceboerg00` (Larp AMD), `Bov3rs` (Larp AMD), `Zelbrad` (VIda-LARP), `StormicK` (larp-amd-linux) e `MrStuffnStuff` (MrStuffnStuff/larp-amd-linux).
- **Linux / SteamOS / Proton:** `cadae` e `r32601366`.
- **Controles, entrada, ultrawide, interface e localização:** `greedtv92`, `IndianStalker`, `860776819`, `Logard0`, `Lynat1k`, `Wraithstalker90`, `H-Bole`, `Magn-coder`, `SheppardX`, `Omnicrash` e `compl3xity1337`.
- **Moderação comunitária:** Xinsys e NotPecunia.

A relação acima reproduz os nomes/grupos destacados no README público consultado. Histórico de commits, pull requests e eventuais novos avisos upstream podem acrescentar autores.

## 2. Larp AMD

- Repositório e README do projeto em <https://git.gtahub.st/github/iceboerg00--larp-amd>
- Licença informada pelo upstream: GNU GPL-3.0-or-later.
- Autor/mantenedor do fork: **iceboerg00**.

O projeto se declara um fork do LarpCity/LARP, com foco em placas AMD Radeon (RX 6000, RX 7000 e RX 9000). O README atual também declara que o fork pode funcionar em NVIDIA e Intel, embora o RunnerAuto mantenha a seleção de releases e recomendações conforme o fabricante do pacote publicado.

### Créditos reconhecidos pelo Larp AMD

- `larpcity/larp` e `gamingwithhomie/larp`, incluindo seus colaboradores.
- **VIctory**, de Marvisak e colaboradores.
- **Darner**, incluindo contribuições de DualSense, prompts de controle e câmera pelo mouse.
- **MrEikka / jaxe**, pelas correções relacionadas a RX 6000.
- Todos os autores cujos pull requests foram integrados ao `larp-amd`; o README direciona aos contribuidores do GitHub e às notas de cada release para a atribuição por alteração.

Para a atribuição exata de uma build, consulte os contribuidores, commits e release notes do tag que foi instalado.

## 3. LarpCity Neo — experimental

- Projeto/repositório: <https://github.com/larpcity/larpcity-neo>
- README: <https://github.com/larpcity/larpcity-neo/blob/main/README.md>
- Avisos de terceiros: <https://github.com/larpcity/larpcity-neo/blob/main/THIRD-PARTY-NOTICES.md>
- Licença informada pelo upstream: GNU GPL-3.0-or-later.

LarpCity Neo é a edição experimental em C++ do LarpCity; não é a versão principal. O README declara que o projeto reconhece as fundações CNF `larp`, VIctory (Marvisak e colaboradores), Darner e todos os colaboradores listados nos créditos do LarpCity principal. Os avisos de código de terceiros estão no arquivo `THIRD-PARTY-NOTICES.md` do repositório Neo. Preserve esse arquivo quando redistribuir os artefatos Neo.

## 4. MiniXS

- Projeto/repositório: <https://github.com/Androtim/MiniXS>
- README: <https://github.com/Androtim/MiniXS/blob/main/README.md>
- NOTICE upstream: <https://github.com/Androtim/MiniXS/blob/main/NOTICE>
- Licença informada pelo upstream: GNU GPL-3.0-or-later.
- Autor/mantenedor principal: **Androtim**.

O MiniXS é um runtime de compatibilidade Direct3D 12 para Windows, mantido como projeto independente e com suporte upstream a GPUs AMD e NVIDIA. No RunnerAuto, ele pode ser instalado em ambas as categorias, sem misturar os diretórios: `Ports/AMD/MiniXS/` e `Ports/NVIDIA/MiniXS/`.

### Autores, bases e contribuidores reconhecidos pelo README/NOTICE

- **Base e ecossistema LARP:** `larpcity/larp` (anteriormente `gamingwithhomie/larp`), CNF / LARP inicial, Darner e contribuidores do upstream.
- **Contribuidores e agradecimentos recentes:** `KittyCat` (agradecimento incluído pelo mantenedor no README/PR #583; consulte também o NOTICE do commit/release para a atribuição integral).
- **Contribuidores de pull requests destacados:** `ZerefDragnee1l`, `brunofgmag`, `MertBak`, `Dr.Jumbled` / `aptenstudio`, `eipastel`, `ExzoTikStyle`, `erdtreefaithful`, `AntoanBG3`, `SnakeD`, `janvitos`, `vMohammad24`, `4ledmt`, `Gauss999`, `Tuxeeee`, `smacket-dev`, `SophieTheDoe`, `RussianSanta12`, `jfmmm` e `dot-mike`.
- **Forks e otimizações comunitárias integrados:** `CaullenOmdahl/Boxon`; `iceboerg00/larp-amd`; e o trabalho dos contribuidores do **Gimzzy**.
- **Testes e contribuições de comunidade destacados:** **Sott**, por correções de DXR 1.1 (`TMin`/`rsqrt`) e guards de empty-mesh em `v2.1`, além das pessoas que enviam logs, relatórios de falha e telemetria em Fluxer/GitHub Issues.
- **Histórico MiniVI v1** mencionado pelo upstream: `trustno1-coder/VIctory-NVIDIA`, `readmet3xt-lab/foxhound`, `Marvisak/VIctory`, `fxceless/victory-fork`, `codec-d/cool_fox`, `avatarmanz/VIctory-7900XTX`, `Belobug/VIctory-Belobug-AMD`, `HUAXIANs/VIctory-RTX` e `DexNom/VIctory`.

### Bibliotecas de terceiros citadas pelo MiniXS

- **AMD Direct3D 12 Memory Allocator (D3D12MA)** — licença MIT, conforme atribuição do README do MiniXS.
- **Microsoft mimalloc** — licença MIT, conforme atribuição do README do MiniXS.

O upstream declara que o arquivo `NOTICE` contém atribuições mais completas, incluindo autoria por PR/commit. A lista nominal acima é a que está destacada no README; para uma release publicada, mantenha também o NOTICE original do tag efetivamente usado. Não substitua o NOTICE por esta síntese.

## 5. VODKA

- Projeto/repositório: <https://git.gtahub.st/skuza/vodka>
- README: <https://git.gtahub.st/skuza/vodka/blob/main/README.md>
- Licença informada pelo upstream: GNU GPL-3.0-or-later.
- Autor/mantenedor: **skuza** (`skuza-oss`).
- Compatibilidade indicada pelo upstream (release v0.7.0, 12/12/2026): Windows x64 e CPU x86-64-v3/AVX2; NVIDIA RTX permanece a plataforma testada e AMD Radeon RDNA2+ foi adicionada em caráter experimental. A release recomenda FSR, Frame Generation desligado e recursos NVIDIA desativados em Radeon; efeitos específicos podem continuar ausentes e gameplay Radeon ainda requer testes da comunidade. No RunnerAuto, NVIDIA fica em `Ports/NVIDIA/VODKA/` e AMD em `Ports/AMD/VODKA/`, usando o mesmo `vodka-win64.zip`. Intel não é suportada nessa release.

### Fundações e autores reconhecidos pelo README do VODKA

- **VIctory** — Marvisak e colaboradores; camada original de compatibilidade Xbox Series.
- **XCL** — ivall e colaboradores; referência de comportamento do título.
- **Darner** — TrustNo1 e colaboradores; bindings de mouse/teclado, mouse look 1:1, hooks de mapa/menu e partes de pós-processamento. O README também reconhece VIda e o VI-Patch de **ZiZc3** como origens de determinados efeitos.
- **CNF `larp`** — base direta do código, com seus contribuidores.
- **Community Enhanced `gamingwithhomie/larp`** — correções de comportamento, estabilidade, desempenho e efeitos de tela, com seus contribuidores.
- **VI-Ultrawide** — **outcome**, com suporte ultrawide e resoluções personalizadas integrado ao VODKA.
- **Universal MFG-Unlocker** — **dashdogy**, obtido sob demanda pelo mecanismo documentado pelo VODKA para habilitar recursos NVIDIA específicos.
- **OceanDrive** — **SpaYco** e colaboradores; compilação assíncrona de PSOs e otimizações relacionadas, sob GPL-3.0 segundo o README do VODKA.
- **LarpCity** — colaboradores do `larpcity/larp`; o README do VODKA relaciona dezenas de pull requests integradas entre `v0.3.0` e `v0.4.0` (incluindo `#930`, `#1017`, `#1092`, `#1127`, `#1140`, `#1400`, `#1403`, `#1418`, `#1432`, `#1436`, `#1437`, `#1444`, `#1447`, `#1459`, `#1465`, `#1477`, `#1526`, `#1549`, `#1585`, `#1640`, `#1679`, `#1684`, `#1700`, `#1712`, `#1713`, `#1716`, `#1717`, `#1719`, `#1735`, `#1755`, `#1769`, `#1774`, `#1818`, `#1820`, `#1837`, `#1860`, `#1864`, `#1874`, `#1965`, `#2458`, `#3096`, `#3121`, `#3145`, `#3251` e `#3531`).
- **GIMZZY** — `GimzzyLarpSrcV3.0.0`, reconhecido por correções de áudio, RAM/VRAM, sincronização e shader passes.
- **DropItLikeItsHot** — `RicerBoy/DropItLikeItsHot`.
- **MiniXS** — `Androtim/MiniXS`.
- **Boxon** — `CaullenOmdahl/Boxon`.
- **Controles nativos de mouse/teclado:** `CNF-Mouse-Keyboard`, `Night6767/NativeKeyboardandMouse`, Darner e `larpcity/larp`.

O README do VODKA avisa que os fontes de terceiros mantêm seus próprios avisos e que cada release binária deve ser publicada com acesso equivalente ao código-fonte completo correspondente àquela build, incluindo scripts de compilação, fontes de shaders e launcher quando aplicável. O pacote binário do VODKA também oferece runtimes baixados separadamente e seus próprios termos; preserve os avisos gerados para esses componentes.

## 6. Regras de crédito e redistribuição no RunnerAuto

1. O arquivo `../LICENSE` (MIT) cobre o código original do RunnerAuto. Não altera nem substitui a licença de um projeto externo.
2. Os projetos são obtidos sob demanda e ficam em diretórios separados; os instaladores do RunnerAuto não devem incorporar executáveis dos projetos sem uma revisão de licenças e obrigações de código-fonte.
3. Não remova ou substitua arquivos upstream `LICENSE`, `NOTICE`, `THIRD-PARTY-NOTICES.md`, `COPYING`, checksums ou outros avisos legais.
4. Se uma futura release do RunnerAuto redistribuir um binário de MiniXS, VODKA, LarpCity, Larp AMD ou LarpCity Neo, anexe o código-fonte exato correspondente e os avisos exigidos pela licença e pela release. Para VODKA, cumpra expressamente a exigência de disponibilizar o fonte completo do build binário correspondente.
5. As listas nominais foram compiladas dos READMEs públicos consultados em 11/12/2026. Elas não substituem o histórico de commits/PRs nem Notices específicos de versões. Atualize este documento antes de cada publicação que passe a redistribuir novos projetos ou builds.
6. Nenhum dos projetos listados é apresentado como afiliado ou endossado pelo desenvolvedor/publicador do jogo. O usuário deve fornecer os arquivos de jogo legalmente obtidos.


## 7. Sherex AMD

- Projeto/repositório: <https://github.com/lyrio4148-code/Sherex-AMD>
- Releases: <https://github.com/lyrio4148-code/Sherex-AMD/releases>
- Licença declarada pelo repositório: GNU GPL-3.0; cópia integral em `LICENSES/sherex-amd.txt`.
- Projeto/organização de autoria: `lyrio4148-code`; releases públicas também indicam manutenção por `edsjr019-sudo`.
- A release estável consultada para integração foi `Sherex-AMD-1.15.28-win64.zip`, baseada em VODKA 0.5.5 e direcionada a GPU AMD.
- O pacote oficial contém `sherex-launcher.exe`. O RunnerAuto instala o ZIP e abre esse launcher; não substitui sua interface nem assume a gestão interna de presets, saves, cache ou preparação de shaders.
- Créditos de base: VODKA (`skuza/vodka`) e o ecossistema LARP/shader translator citados no README upstream do Sherex. Mantenha os arquivos `LICENSE`, `NOTICE` e créditos presentes no pacote original, sem substituir por esta síntese.
- Sherex RDNA é uma variante experimental separada e não é incluída nesta integração.


## 8. JAXE — AMD

- Projeto/repositório: <https://git.gtahub.st/MrEikka/jaxe>
- Releases: <https://git.gtahub.st/MrEikka/jaxe/releases>
- Autor/mantenedor: **MrEikka**.
- Licença informada pelo upstream: **GNU GPL-3.0-or-later** (texto GPLv3 em `jaxe-gpl-3.0.txt`).
- Compatibilidade publicada: Windows e GPUs AMD Radeon RX 6000 ou mais recentes; o projeto se apresenta como camada de compatibilidade Xbox Series otimizada para Radeon.
- O RunnerAuto baixa o ZIP de release `jaxe-v*.zip`, preserva os arquivos originais do pacote e chama `jaxe.exe run <game.exe> --execute --console series-x|series-s`.

O README upstream reconhece componentes de terceiros, incluindo **Intel XeSS**, **AMD FidelityFX**, **OptiScaler** e outros componentes empacotados. Cada componente conserva seus próprios autores, avisos e licenças. O RunnerAuto não substitui esses documentos por esta síntese: os arquivos legais distribuídos na release são mantidos dentro da instalação JAXE em `Ports/AMD/JAXE/`.

As atribuições desta seção identificam o projeto principal e não pretendem listar todos os contribuidores individuais ou autores das dependências agrupadas. Para atribuição completa de uma versão específica, consulte os arquivos `LICENSE`, `NOTICE`, `THIRD-PARTY-NOTICES` e metadados incluídos no ZIP do tag instalado.

## 9. Project-Kovak

- Repositório atual / espelho de releases: <https://git.gtahub.st/github/wagnur--Project-Kovak>
- Releases: <https://git.gtahub.st/github/wagnur--Project-Kovak/releases>
- Repositório upstream citado anteriormente: <https://github.com/wagnur/Project-Kovak>
- Projeto/mantenedor: **wagnur** e contribuidores identificados no histórico upstream.
- Licença declarada no repositório consultado: **GNU GPL-3.0-or-later**. Cópia do texto GPLv3: `project-kovak-gpl-3.0.txt`.
- Integração RunnerAuto: instala o pacote Windows oficial e inicia exclusivamente `kovak-launcher.exe`; `kovak.exe` deve permanecer ao lado do launcher. A escolha/confirmação da pasta do jogo, runtimes e opções do projeto continuam gerenciadas pelo launcher oficial. O RunnerAuto não traduz nem substitui os controles internos do Kovak.
- Compatibilidade: NVIDIA documentada pelo projeto; AMD Radeon RDNA2+ é indicada upstream como experimental. O RunnerAuto mantém essa distinção no cartão e não trata AMD como suporte estável.
- Preserve `LICENSE`, `NOTICE`, arquivos de configuração e demais avisos incluídos no pacote original.

## 10. SHADDER

- Repositório oficial: <https://github.com/shadder6/SHADDER>
- Releases: <https://github.com/shadder6/SHADDER/releases>
- Projeto/mantenedor: **shadder6** e contribuidores identificados no histórico upstream.
- Licença declarada no repositório consultado: **GNU GPL-3.0**. Cópia do texto GPLv3: `shadder-gpl-3.0.txt`.
- Integração RunnerAuto: instala o pacote Windows oficial e inicia exclusivamente `Shadder.exe`. A seleção do executável do jogo, presets de VRAM, preparação de shaders e comando PLAY permanecem sob controle do launcher SHADDER.
- Compatibilidade: o projeto documenta suporte a tecnologias NVIDIA e alternativas de upscaling para AMD; mantenha os requisitos e os avisos específicos da release instalada, sem assumir equivalência de recursos entre fabricantes.
- Preserve `LICENSE`, `NOTICE`, arquivos de configuração e demais avisos incluídos no pacote original.

## 11. Limites da integração de launchers nativos

Para Project-Kovak e SHADDER, os botões **JOGAR** e **EDITAR OPÇÕES** abrem a interface gráfica oficial do próprio projeto. Presets e opções originais são editados e salvos no launcher upstream; o RunnerAuto não injeta argumentos genéricos nem altera arquivos nativos de configuração. A detecção/encerramento de processos usa a árvore do launcher e, quando já configurada, a pasta do jogo registrada no RunnerAuto.

## 12. VODKA RDNA

[VGLALALA e colaboradores](https://git.gtahub.st/github/VGLALALA--vodka-rdna) mantêm o fork para Radeon do [VODKA de skuza-oss](https://github.com/skuza-oss/vodka). Consulte a [licença GPL-3.0](https://git.gtahub.st/github/VGLALALA--vodka-rdna/src/branch/main/LICENSE), o código da tag correspondente e os avisos de terceiros incluídos na [release](https://git.gtahub.st/github/VGLALALA--vodka-rdna/releases).

O RunnerAuto usa a interface de linha de comando e baixa os pacotes separadamente. O código do motor, os shaders e os binários de terceiros não integram esta distribuição. Os shaders vêm do pacote Windows do VODKA v0.7.7. O Agility SDK da Microsoft, o FidelityFX da AMD e o SDL3 mantêm seus próprios termos e avisos.

## Larp Zer0 AMD

[Gatewayzero](https://github.com/Gatewayzero/larp-zer0-amd) mantém o fork. O motor LARP usa GPL-3.0-or-later, salvo indicações específicas do projeto. Consulte os créditos do README, incluindo LarpCity, SousaTrashBin e VODKA, e os arquivos de licença e NOTICE do pacote para a lista completa. Agility SDK, FidelityFX, XeSS e modelos DLSS possuem termos próprios.

O RunnerAuto baixa o ZIP das [releases oficiais](https://github.com/Gatewayzero/larp-zer0-amd/releases) sob demanda. O código distribuído do RunnerAuto não inclui o motor ou suas DLLs. Ao iniciar, gera uma cópia local adaptada do script com a seleção de console e as opções explícitas do perfil. O arquivo original é preservado.

## Integrações acrescentadas no RunnerAuto 1.3.0

- [Radeon City](https://github.com/Motatech2009/RadeonCity), de Motatech2009. A versão 0.6.0 distribui o código do motor em `RUNTIME/SherexRuntime_Fontes.zip` e o patch 0.6.1. Valores do catálogo extraídos de `crates/larp-game/src/settings.rs`, `src/GraphicsOptions.cs` e `src/Runtime.cs`. Os shaders vêm de [Sherex AMD 2.4.28](https://github.com/lyrio4148-code/Sherex-AMD/releases/tag/2.4.28).
- [Clancy](https://github.com/ka1qux/clancy-larp), de ka1qux e colaboradores. A versão 1.10.0 documenta a origem e a licença nos arquivos NOTICE e LICENSE. Consulte `crates/clancy-game/src/settings.rs` para as opções do motor e `apps/clancy-launcher/src/deps.rs` para os componentes.

## PengVIn 0.3.0

Créditos à equipe [PengVIn](https://radicle.network/nodes/iris.radicle.network/rad%3Az2K8fticzSEZb5PF9YDFk2GHY3V3b). O pacote de presets enviado identifica a licença [GPL-3.0-or-later](PengVIn.txt) e a revisão `bd66bedcb0c35edd55cee7e90a3a0a9e207dce47`. O [espelho indicado no pacote](https://git.gtahub.st/joshdude/PengVIn) documenta a procedência informada. A distribuição inclui tabelas reorganizadas em JSON, sem o executável, código do motor ou arquivos de jogo. A licença MIT do RunnerAuto não substitui a dos materiais de terceiros.

## StivenLVDK

[StivenLVDK](https://github.com/Stiven0101/StivenLVDK) foi criado por **Stiven Melo (Stiven0101)**. [Releases oficiais](https://github.com/Stiven0101/StivenLVDK/releases) · [GPL-3.0](StivenLVDK.txt) · [Créditos e licenças do projeto](https://github.com/Stiven0101/StivenLVDK#créditos).

O projeto utiliza VODKA de skuza, Larp e larp-amd de iceboerg00. Os componentes de terceiros mantêm suas licenças. O RunnerAuto não redistribui os binários do StivenLVDK.


## 13. Larp More Better

- Projeto/repositório: <https://github.com/larp-more-better/larp-more-better>
- Releases: <https://github.com/larp-more-better/larp-more-better/releases>
- Release integrada: `v0.8.1` · `LarpMoreBetter-0.8.1.zip`.
- Execução por CLI com `bin/larp.exe`.
- SHA-256 publicado para o pacote completo: `4366518eda1362ad040477a591da75699098dbb70355e000490974cc29d7c724`.
- O pacote reconhece contribuições de **CuddlyBlanket** (`larp-frontier`), **skodar**, **Beer**, **Vodka**, **dualsense-ps5-compatibility**, **SAxense**, **RenoDX / clshortfuse** e outros colaboradores listados pelo upstream.
- Licença do código-fonte indicada pelo upstream: **GPL-3.0-or-later**; componentes individuais podem usar licenças próprias, incluindo MIT. Consulte o [`LICENSE`](https://github.com/larp-more-better/larp-more-better/blob/main/LICENSE), [`CREDITS.md`](https://github.com/larp-more-better/larp-more-better/blob/main/CREDITS.md) e `bin/legal/THIRD-PARTY.txt` da release instalada.
- O pacote contém `bin/legal/LICENSE.txt` e `bin/legal/THIRD-PARTY.txt`. O RunnerAuto preserva esses arquivos junto aos binários `bin/larp.exe`, `bin/larp-znver5.exe` e às bibliotecas. DLSS/Streamline, AMD FidelityFX e Intel XeSS possuem licenças/avisos próprios.
- O upstream publica artefatos Windows x64; esta integração executa o motor Windows no Linux por GE-Proton em caráter experimental, sem declarar suporte Linux nativo.

## 14. Victory Bogdy

- Projeto do usuário / Radicle: <https://radicle.network/nodes/oak.radicle.garden/rad%3AzAcnoYcDAjaT2pVwiEwrtdHZ2DRk>
- Autor/mantenedor: **ByBogdy**.
- Upstream e releases do motor: <https://git.victorybogdy.com/victory-bogdy/victory-bogdy/releases>
- Motor AMD Radeon v3.1.0, `victory-amd.exe`.
- SHA-256 do ZIP reunido em ordem de .001 a .004 — `03402a3f5a4c821f9350c398a9f7201443dba07857cee04717fa6eb84ca3fc26`.
- Requisitos publicados para a build integrada: Windows x64, CPU com AVX2, BMI2 e FMA; GPU AMD Radeon.
- Licença do projeto indicada pelo upstream: **GPL-3.0**. Consulte o [`LICENSE`](https://git.victorybogdy.com/victory-bogdy/victory-bogdy/src/branch/main/LICENSE), o [`README`](https://git.victorybogdy.com/victory-bogdy/victory-bogdy) e o `NOTICE.md` das releases para créditos e avisos de terceiros. O NOTICE da release referencia, entre outras bases, VODKA, VODKA RDNA e contribuições de Jarvis e Whiskey.
- O RunnerAuto baixa as quatro partes do motor e confere o SHA-256 antes de extrair os arquivos.
- O upstream declara Windows x64, CPU AVX2/BMI2/FMA e AMD Radeon para V3.1.0; não declara build Linux nativa. No Linux, esta integração é experimental via GE-Proton.
