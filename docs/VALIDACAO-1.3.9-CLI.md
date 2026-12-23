# RunnerAuto 1.3.9 — Larp More Better e Victory Bogdy

## Uso

1. Selecione o projeto na Home e instale o motor em Versões. O registro antigo do Victory Launcher 2.4.0 deixa de ser aceito como motor. Instale a versão 3.1.0. Os arquivos antigos permanecem no disco.
2. Em Instalados, indique a pasta que contém `game_scarlett_master.exe`.
3. Escolha o console, o preset gráfico, a resolução, o modo de janela, o upscaling, o modo de upscaling, o gerador, a geração de quadros e o limite de FPS. Selecione um gerador compatível para liberar o multiplicador.
4. A engrenagem de Perfil abre o editor. As opções disponíveis dependem da versão do motor e da GPU. O editor expõe 17 opções no Larp e 27 no Victory. As alterações manuais usam o preset Personalizada.
5. Jogar usa o motor com `run <caminho do jogo> --execute --console series-s --` ou `series-x`. No Linux, a execução dos binários Windows via Proton é experimental.

| Projeto | Pacote aceito | Executável |
| --- | --- | --- |
| Larp More Better 0.8.1 | LarpMoreBetter-0.8.1.zip | LarpMoreBetter-0.8.1/bin/larp.exe |
| Victory Bogdy 3.1.0 para AMD | victory-bogdy-v3.1.0-windows-x64-x86-64-v3.zip.001 a .004 | victory-amd.exe |

O instalador verifica o SHA-256 do arquivo completo e as dependências do pacote. Uma falha antes da publicação não apaga a instalação anterior. Pastas que já existiam antes desta atualização são preservadas.

## Verificação técnica

- A suíte geral do Cargo inclui o teste de pacote recusado, a seleção do ZIP multipartes, a edição por clique, a restauração das configurações, a troca de presets e a importação e exportação de saves.
- O teste adicional `direct_ports::install_live_catalog` consulta os dois catálogos, baixa os pacotes, verifica a integridade e publica em diretório temporário. Em CI com proxy TLS, `RUNNERAUTO_TEST_CA_BUNDLE` aceita o PEM de confiança do ambiente apenas em compilações de teste.
- O teste `direct_ports::tests::official_direct_packages` usa os dois ZIPs completos em `RUNNERAUTO_FIXTURES`. Confere a instalação, a redescoberta, o executável, os argumentos para os dois consoles e os nove rótulos do Perfil no egui.
- As verificações de compilação usam `cargo check --locked` e `cargo check --locked --target x86_64-pc-windows-gnu`. Há avisos de código não utilizado. As auditorias de localização abrangem pt-BR, en-US e es-ES.
- Os testes de instalação usam Linux e dispensam a preparação real do Proton. O teste de comando usa um caminho de exemplo com espaços. Não foram executados o jogo, uma sessão gráfica Windows, uma sessão real de Proton ou medições de FPS.

## Fix4 · Janelas de console

A preferência **Janelas CMD dos projetos** vem desligada. No Windows, a primeira abertura desta revisão desativa uma vez a opção antiga, inclusive se ela estava ligada manualmente. A configuração anterior não diferenciava a ativação manual do antigo padrão. As alterações seguintes ficam salvas. No Linux, uma escolha já salva na revisão anterior é preservada.

O Windows recebe a opção de criação do console antes de executar o motor ou o script. No Linux, o RunnerAuto redireciona a saída para logs e usa o caminho Windows no Proton quando a opção está desligada. Em X11 e XWayland, a verificação adicional oculta consoles Wine identificados como pertencentes àquela execução. Essa etapa depende de a janela expor PID e classe e de o processo herdar a identificação da sessão. Ela não controla superfícies Wayland nativas. Um programa que abre uma janela própria separadamente pode exigir tratamento específico.

## Fix4 · Victory Bogdy no Linux

Ative **Monitorar desempenho** antes de clicar em **Jogar**. Após pelo menos 30 segundos de quadros válidos, encerre o jogo e consulte **BENCHMARKS**. A captura direta usa os intervalos de apresentação Vulkan. O MangoHud continua disponível se a camada privada não carregar no ambiente do Proton. O aplicativo grava uma sessão por execução e seleciona um único fluxo de quadros. A RAM e a VRAM dependem dos dados disponíveis no sistema e no driver.

Os testes de integração usam o programa de teste descrito em [PENGVIN.md](PENGVIN.md) com Mesa lavapipe. Para testar os três cenários, instale o MangoHud no ambiente do teste e aponte a variável para o executável de teste compilado.

```bash
RUNNERAUTO_TEST_VULKAN_PROBE=/tmp/ra-pengvin-probe cargo test --locked monitor::linux::victory_ -- --include-ignored --nocapture
```

O teste executa uma aplicação Vulkan de diagnóstico com a configuração de captura do Victory. Verifica a recepção ao vivo, a gravação única e o ranking em uma biblioteca temporária. A validação no jogo requer o motor, o jogo, um ambiente Proton compatível e a GPU do usuário.
