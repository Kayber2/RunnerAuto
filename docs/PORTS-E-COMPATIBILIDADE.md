# Projetos integrados e compatibilidade

A integração e a disponibilidade dependem das releases publicadas pelos mantenedores upstream. Verifique sempre as notas e os requisitos da versão escolhida.

| Projeto | Compatibilidade integrada | Observações |
|---|---|---|
| LarpCity (`larpcity/larp`) | Windows AMD/NVIDIA; Linux/Proton quando o upstream publicar um pacote correspondente | Edição principal. |
| LarpCity Neo (`larpcity/larpcity-neo`) | Windows AMD/NVIDIA conforme assets publicados | Experimental, instalada separadamente do LarpCity principal. |
| LARP AMD (`iceboerg00/larp-amd`) | AMD Radeon conforme release | Fork independente com seus próprios termos e changelog. |
| [Larp Zer0 AMD](https://github.com/Gatewayzero/larp-zer0-amd/releases) | Windows x64 · AVX2 · Radeon RDNA 2–4 / NVIDIA | Gatewayzero. ZIP oficial com Agility SDK, FSR, XeSS e modelos DLSS. Os recursos dependem da GPU e do driver. |
| MiniXS (`Androtim/MiniXS`) | Windows x64, AMD e NVIDIA | Consulta as releases oficiais e baixa automaticamente o asset `MiniXS.exe`; MiniXS-Launcher é complementar. |
| VODKA (`skuza-oss/vodka`) | Windows x64, NVIDIA ou AMD Radeon RDNA2+ experimental; CPU AVX2 obrigatória | Usa `vodka.exe` e o asset `vodka-win64.zip`; aplica FPS, DLSS em NVIDIA ou FSR em AMD no `settings.ini`. Em AMD, somente releases estáveis v0.7.0+ são listadas. |
| [VODKA RDNA](https://git.gtahub.st/github/VGLALALA--vodka-rdna/releases) | Windows x64 · AMD Radeon RDNA2+ · AVX2 | VGLALALA · `vodka-rdna-win64.zip` · FSR · Agility SDK 1.620.2 |
| Sherex AMD (`lyrio4148-code/Sherex-AMD`) | Windows x64, AMD Radeon | Mantém scripts e componentes do pacote upstream. |
| JAXE (`MrEikka/jaxe`, Forgejo) | Windows, AMD Radeon RX 6000 ou mais recente | Executa por CLI; manter os notices do pacote. |
| Project-Kovak (`git.gtahub.st/github/wagnur--Project-Kovak`) | Windows x64, NVIDIA; AMD Radeon experimental | RunnerAuto usa o runtime `kovak.exe`; não abre `kovak-launcher.exe`. Não oferece controles gráficos sem formato verificável. |
| [Radeon City](https://github.com/Motatech2009/RadeonCity/releases) | Windows x64 · AMD Radeon | 0.6.0 · Sherex AMD 2.4.28 · FSR / XeSS |
| [Clancy](https://github.com/ka1qux/clancy-larp/releases) | Windows x64 · AMD / NVIDIA / Intel Arc | 1.10.0 · Series S/X · Direct3D 12 |
| [StivenLVDK](https://github.com/Stiven0101/StivenLVDK) | Windows x64 · NVIDIA RTX / AMD experimental | Stiven Melo · v3.9+ · GPL-3.0 |
| [PengVIn](https://radicle.network/nodes/iris.radicle.network/rad%3Az2K8fticzSEZb5PF9YDFk2GHY3V3b) | Linux x86_64 · TOML | Equipe PengVIn · GPL-3.0-or-later |
| [Larp More Better](https://github.com/larp-more-better/larp-more-better/releases) | Windows x64 · AMD / NVIDIA / Intel; Linux experimental via GE-Proton | CLI `bin/larp.exe` v0.8.1. Licenças em `bin/legal/`. |
| [Victory Bogdy](https://git.victorybogdy.com/victory-bogdy/victory-bogdy/releases) · [Radicle](https://radicle.network/nodes/oak.radicle.garden/rad%3AzAcnoYcDAjaT2pVwiEwrtdHZ2DRk) | Windows x64 · AMD Radeon; Linux experimental via GE-Proton | CLI `victory-amd.exe` v3.1.0. Pacote em quatro partes. CPU AVX2/BMI2/FMA. |
| SHADDER v10.0 (`shadder6/SHADDER`) | Windows x64, NVIDIA e AMD | RunnerAuto usa `shadder-v10-engine.exe`; não abre `Shadder.exe`. Os presets avançados são ajustados no menu F10 em jogo. Intel Arc não é habilitada sem confirmação explícita do upstream. |

O RunnerAuto não garante que toda release futura continue compatível. O repositório upstream é a fonte de verdade para requisitos, hashes, limitações e notas de versão.

## Independência e licenças

Cada projeto mantém autor, mantenedor, marca e licença próprios. A licença MIT do RunnerAuto não cobre esses projetos. Consulte `LICENSES/PORTS-AUTORES.md` e mantenha os arquivos `LICENSE`, `NOTICE` e `THIRD-PARTY-NOTICES` recebidos no pacote.

## VODKA RDNA

Escolha AMD e abra VODKA RDNA. Selecione uma [release oficial](https://git.gtahub.st/github/VGLALALA--vodka-rdna/releases) com `vodka-rdna-win64.zip`. O RunnerAuto usa `vodka.exe` diretamente. O primeiro preparo requer internet para obter os shaders de substituição do VODKA v0.7.7 e os runtimes com hashes verificados. O SDK fica em `Cache/SDK/AMD/VODKA-RDNA`. O cache de compilação é separado dos shaders de substituição.

A instalação fica em `Ports/AMD/VODKA-RDNA`. O editor usa `Data/AMD/VODKA-RDNA/<versão>/7952987A/settings.ini`. Para começar, experimente FSR em Qualidade e geração de quadros desligada. Para renderização neural em versões compatíveis, extraia manualmente o pacote opcional `vodka-nr-win64.zip` da mesma release ao lado do executável. O editor verifica a presença de `nr/vodka_nr.dll`. O autor indica RX 7000 e RX 9000 para esse recurso.

## Radeon City e Clancy no RunnerAuto 1.3.0

Configure a pasta que contém `game_scarlett_master.exe`, selecione o projeto e escolha Instalar. Aguarde a conclusão da preparação dos componentes. Em Perfil, abra a engrenagem para escolher o console e editar as opções. Os arquivos de jogo e os motores de terceiros são obtidos separadamente.

O pacote Radeon City 0.6.0 inclui o motor `RUNTIME/vodka-radeoncity-0.6.1.exe`. O instalador procura o ZIP oficial do Sherex AMD 2.4.28 em `Download/ports/AMD/Sherex-AMD/2.4.28`. Se necessário, baixa uma cópia temporária de cerca de 127 MB e extrai apenas os shaders. A pasta do Sherex permanece intacta. O RunnerAuto usa pastas de dados próprias por GPU, projeto e versão. Para aproveitar uma partida anterior, exporte o save da origem e importe no destino com o jogo fechado.

Os dois botões Cidade aplicam ajustes gráficos para 1080p com FSR e geração de quadros desligada. A meta de 30 FPS não é uma medição. A aba de qualidade permite remover a substituição de distância de visão de 75%. O motor recebe os campos `rc_*` da seção `[runnerauto]` por variáveis de ambiente na inicialização.

O Clancy usa `bin/clancy.exe`. O catálogo vem de `crates/clancy-game/src/settings.rs` da versão 1.10.0. O instalador prepara Agility SDK 1.620.2, FSR e, em NVIDIA, DLSS. DittoSR e Frame Warp dependem das bibliotecas opcionais correspondentes. A integração cobre o motor Windows. O ZIP Linux fica fora desta versão.

Os dois adaptadores iniciam o motor por linha de comando. Ferramentas exclusivas das interfaces originais, como o teste de direção cronometrado do Radeon City e o painel de suporte do Clancy, continuam nos aplicativos originais.

## Execução direta de Larp More Better e Victory Bogdy

Instale a versão do motor em Versões. Se você instalou somente o launcher Victory 2.4.0, instale a v3.1.0 para jogar. Em Instalados, selecione a pasta que contém `game_scarlett_master.exe`. Ajuste o Perfil ou abra o editor pela engrenagem. Jogar chama o motor diretamente com o título e o console selecionado. No Linux o RunnerAuto prepara o GE-Proton.

O seletor permite GE-Proton automático, Proton da Valve (incluindo 11.0-3 e Experimental), Proton-CachyOS e Proton-EM, desde que as pastas estejam presentes. Ao escolher outro runtime, uma confirmação é solicitada; a escolha usa um prefixo separado por projeto/runtime. UMU-Proton não é oferecido como distribuição selecionável. O `umu-run` continua sendo o wrapper técnico usado para iniciar Proton no Linux.
