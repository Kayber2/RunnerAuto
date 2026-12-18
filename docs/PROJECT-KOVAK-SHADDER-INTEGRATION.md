# Integração Project-Kovak e SHADDER

## Regra do RunnerAuto

O RunnerAuto não abre `kovak-launcher.exe` nem `Shadder.exe`. Os adaptadores de execução direta chamam os runtimes (`kovak.exe` e `shadder-v10-engine.exe`) e não fazem fallback para interfaces gráficas de terceiros. Se o runtime, o executável do jogo ou o comando esperado estiver ausente/inválido, a inicialização falha com erro explícito.

## Project-Kovak

- A instalação gerenciada exige `kovak.exe` e mantém os arquivos complementares do pacote ao lado dele.
- O adaptador envia o executável do jogo para o runtime e usa os diretórios de dados/cache separados do RunnerAuto.
- NVIDIA é a configuração testada indicada pelo upstream; AMD Radeon é experimental. Intel não está habilitada.
- Não são simulados controles de upscaling, Frame Generation ou presets gráficos sem um contrato de configuração verificável.

## SHADDER v10

- A instalação gerenciada identifica `shadder-v10-engine.exe`; `Shadder.exe` não é usado pelo RunnerAuto.
- As cinco seções apresentadas em Configurações do Jogo são: **Presets**, **Display & Upscaling**, **Textures & VRAM**, **Lighting & Visuals** e **Engine & Mods**. Elas descrevem os grupos nativos, sem gravar campos privados ou valores não documentados.
- O upstream documenta Perfis `6 GB Laptop`, `8 GB Mid-Range` e `12 GB+ High-End`, menu de jogo F10, HUD F9 e `F11` para alternar Borderless Fullscreen. Os ajustes de DLSS, XeSS, FSR, texturas e iluminação continuam sob controle do próprio runtime/menu em jogo.
- Intel Arc não é habilitada apenas pela existência de XeSS; a matriz do RunnerAuto exige confirmação explícita de compatibilidade do projeto.

## Limitação de validação

A presença dos executáveis upstream não foi fornecida dentro do código-fonte do RunnerAuto. Portanto, a compilação e a execução real dos comandos precisam ser confirmadas com a release Windows de cada projeto. O projeto não declara esses testes como aprovados.
