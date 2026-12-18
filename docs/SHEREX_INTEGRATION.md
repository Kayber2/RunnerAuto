# Integração Sherex AMD — RunnerAuto 1.0.0

## Fonte de configuração

O upstream Sherex documenta os dados do jogo, F10, cache e logs em `%LOCALAPPDATA%\\sherex-amd`. O RunnerAuto usa `settings.ini` nesse diretório e preserva linhas, comentários e chaves desconhecidas com o parser INI compartilhado.

Antes de gravar, cria `settings.ini.bak`. A gravação dos controles rápidos altera somente as chaves na seção `[picture]`. O preset gráfico percorre as opções reais do motor nas seções correspondentes, preservando comentários e chaves desconhecidas.

## Chaves editadas

| Interface | Chave | Valores gravados |
|---|---|---|
| Preset gráfico | Opções reais das categorias de qualidade, sombras e texturas | Padrão, Baixo, Médio, Alto, Ultra |
| Modo janela | `borderless` | `on`, `off` |
| Upscaling | `upscaler` | `off`, `fsr` |
| Qualidade FSR | `upscaler_mode` | `quality`, `balanced`, `performance`, `ultra performance` |
| Frame Generation | `frame_generation` | `off`, `2x` |
| Gerador | `frame_generator` | `fsr` |
| Limite de FPS | `frame_rate` | número entre 30 e 240 |

Frame Generation exige upscaling; se for ligado com upscaling desligado, o RunnerAuto seleciona FSR Qualidade. O jogo deve ser reiniciado para opções que o motor só aplica na inicialização. A chave `graphics_quality_preset` não é gravada: a documentação do motor registra que não foi encontrado leitor para esse campo, então os presets são aplicados diretamente às opções de qualidade, sombras e texturas.

## Execução sem launcher

O botão JOGAR procura `JOGAR-sem-launcher.cmd` (ou `.bat` legado) no pacote oficial, valida `game_scarlett_master.exe` na Pasta do Game e passa o diretório como primeiro argumento, sem depender do prompt `set /p` nem de um jogo.txt anterior, conforme a sintaxe documentada pelo upstream: `JOGAR-sem-launcher.cmd "<pasta do jogo>"`. O launcher gráfico continua disponível em uma ação separada para preparação de shaders e ajustes avançados.

## Limite deliberado

O README upstream documenta os presets gráficos e as opções rápidas acima, mas não documenta uma chave independente para um “preset do motor” selecionável pelo RunnerAuto. A coluna PERFIL da Home mantém os controles Sherex integrados ao RunnerAuto, no mesmo painel dos demais perfis: preset gráfico, modo de janela, upscaling FSR, Frame Generation e limite de FPS. Os valores são gravados diretamente no `settings.ini` com backup. Sherex não é encaminhado para a página genérica CONFIGURAÇÕES DO JOGO, nem abre a interface gráfica do launcher a partir do botão de presets.


## Saves e cache no RunnerAuto

Na Biblioteca Local, o cartão Sherex AMD disponibiliza SAVE (importar/exportar) e Cache. O RunnerAuto procura primeiro um perfil de save existente em `%LOCALAPPDATA%\sherex-amd`, incluindo `data\7952987A` ou `7952987A`; quando ainda não existe um perfil, usa `%LOCALAPPDATA%\sherex-amd\data\7952987A` como destino padrão. O conteúdo `saves` e `storage` é copiado, sem transportar `settings.ini` de outros motores.

A limpeza de cache apresenta apenas diretórios encontrados; inclui cache local do Sherex e caches de shaders do driver quando presentes. Arquivos bloqueados pelo jogo/driver são informados como ignorados.

## Gerador de quadros do painel Perfil

O painel e o lançamento usam o arquivo nativo `%LOCALAPPDATA%\sherex-amd\data\7952987A\settings.ini`.
O RunnerAuto repassa as escolhas explícitas de `frame_generator` e `frame_generation` pelas variáveis documentadas `LARP_FRAME_GENERATOR` e `LARP_FRAME_GENERATION` ao iniciar o script oficial, sem confundir o gerador com o upscaler. A opção Automático não injeta valor nessas variáveis e remove valores herdados para delegar a decisão ao motor.
O log `runnerauto-sherex-launch.log` registra os valores explícitos enviados. Se FSR constar no log, mas o menu do jogo mostrar XeSS, confira também a disponibilidade de FSR e as configurações impostas pelo script e motor da release utilizada.
A integração foi ajustada conforme o contrato Sherex 2.4.28 documentado no projeto; não foi possível confirmar diretamente o código do Sherex 2.5.28 ou executar o jogo neste ambiente.
