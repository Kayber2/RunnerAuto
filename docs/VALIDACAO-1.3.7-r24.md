# RunnerAuto 1.3.7 · Instalados · r24

A r24 parte da r23 e mantém a versão 1.3.7. O código de layout, as fontes, o shader e o tratamento dos cliques são compartilhados. A seleção na lista muda o painel. Jogar ou Usar projeto ativa a instalação selecionada.

## Comparação com o mockup

As capturas mostram o componente real em uma janela egui de teste no Linux com Xvfb, OpenGL por software e cinco registros de demonstração de projetos existentes. A moldura global, o menu principal e a barra de eventos ficam fora destas capturas. Os registros não têm recibo SHA-256 nem atualização fornecida pelo catálogo. O contador mostra cinco, o selo de verificação fica oculto e o botão Atualizar permanece desativado. Não foram incluídos projetos fictícios no catálogo.

| Largura | Resultado observado |
| --- | --- |
| [800 px](instalados-r24/800.png) | Barra em duas linhas. Capas de 96 × 72, lista acima do painel. É preciso rolar o painel para alcançar os detalhes. |
| [1280 px](instalados-r24/1280.png) | Uma linha no topo. Lista à esquerda e ações alinhadas no painel à direita. |
| [1920 px](instalados-r24/1920.png) | Lista limitada a 400 px. O painel recebe o espaço extra. O enquadramento da capa varia com a largura. |

O botão Localizar usa a lupa do projeto. O menu do PengVIn usa Radicle. Os nomes dos responsáveis vêm do registro de origem, incluindo skuza-oss para VODKA e VGLALALA para VODKA RDNA. O PengVIn só aparece no Linux quando vinculado. Dados de instalação ausentes são exibidos como travessão. Abaixo de 600 px úteis, há rolagem horizontal para preservar os controles. O jogo e os projetos instaláveis dependem da plataforma, GPU e arquivos disponíveis. A busca ignora links de diretórios, pastas de sistema e caches. No Windows procura nas unidades com letra e nas pastas conhecidas. No Linux consulta também pontos de montagem.

## Validação

- Rust 1.100.1. Linux x86_64 com cargo check --locked, cargo test --locked e cargo build --release --locked --bin runnerauto.
- No Linux passaram 461 testes Rust, um da biblioteca e 460 do aplicativo. Sete testes ficaram ignorados por dependerem de pacotes oficiais, downloads ou CSV real do MangoHud. Os testes de interface verificam busca, lista vazia, alinhamento nas três larguras, menu de transferência, bloqueio de operação, confirmação de desinstalação e detalhes. O teste do localizador usa pastas temporárias.
- Os dois testes offline de scripts/test_pengvin_install_retry.py passaram. A simulação cobre falha parcial com nova tentativa e falha em todas as tentativas. O erro de execução do FOV é coberto por legacy_fov_overrides_are_native_integers. Não houve sessão de jogo ou instalação real via Radicle. O log de execução fornecido não identifica a causa da falha intermitente de instalação.
- Os catálogos pt-BR, en-US e es-ES têm 2.055 chaves cada. As auditorias de localização, instalação, descrições, perfis e modo de jogo passaram.
- Para Windows x64, a compilação cruzada usa x86_64-pc-windows-gnu. O ambiente não oferece Windows nativo. O Wine falhou ao iniciar e os testes Windows não foram executados. O fluxo de regressão do repositório contém a execução nativa para Windows.

## Artefatos

O instalador Linux foi verificado, instalado em uma pasta pessoal temporária e aberto em Xvfb. O arquivo instalado foi comparado byte a byte com o binário de release. A desinstalação removeu o executável. O ZIP do Windows contém o executável x64 e seu SHA-256.

| Arquivo | SHA-256 |
| --- | --- |
| RunnerAuto-1.3.7-Linux-r24-x86_64.run | `e9e7f82ceae1f3b8a23305384b3e2550a2b5ed6e035b2c22c23f28c730cc3519` |
| RunnerAuto-1.3.7-Windows-r24-x64.zip | `aed8a9e6ea91d1a2c3768b4e8de45f2483707d47f7f799357087dc3902d67018` |
| RunnerAuto.exe | `6e97ec3fe3a2b5bc00a5c9b9228ed67a44de2ce0e8674087e963337fa257f31b` |
