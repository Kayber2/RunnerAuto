# RunnerAuto 1.3.0 • Auditoria de Radeon City e Clancy

Base preservada em 1.3.0. Revisão em 19/12/2026. Os testes usam Radeon City 0.6.0 com o motor 0.6.1, Sherex AMD 2.4.28 para os shaders e Clancy 1.10.0 para Windows.

## Perfil e Editar Preset

| Verificação | Radeon City | Clancy |
|---|---|---|
| Campos nas seis abas | 119, sendo 111 nativos e 8 de inicialização | 124 nativos |
| Valores individuais testados por escrita e releitura | 578 | 596 |
| Modo de janela | display_mode | borderless |
| Geradores disponíveis conforme hardware | FSR até 4× e XeSS 2× | MVFG até 6×, DLSS conforme GPU, FSR e Ditto 2× |
| GPU no registro | AMD Radeon | AMD, NVIDIA e Intel Arc |

O inventário RadeonCity-Clancy.csv inclui chaves, valores, variáveis, condições e referências ao código de origem. Os valores foram verificados isoladamente. Nem toda combinação faz sentido em todas as GPUs. Cada motor possui 81 opções experimentais cujo efeito durante uma partida depende da implementação de origem.

- O Perfil lê as opções do mesmo catálogo do editor. O perfil Normal do Clancy usa 75% de pedestres, valor disponível no motor, em vez de ignorar o ajuste de 85% inexistente. Perfis reconhecem DittoSR no Clancy e XeSS no Radeon City.
- A importação valida motor, opções, GPU, multiplicador e conflitos de escala. O editor limpa o filtro ao trocar de aba. A seleção Series S/X fica bloqueada durante operações e partidas.
- A distância de desenho do Radeon City tem apenas uma substituição ativa por vez. O RunnerAuto lê o formato anterior e grava as opções de inicialização como comentários reservados na seção runnerauto para o leitor nativo ignorar.
- A suíte verifica a preservação de opções desconhecidas, o retorno ao perfil personalizado, os presets portáteis e a disponibilidade de tecnologias por GPU. DittoSR e Frame Warp dependem dos componentes opcionais do Clancy.

## Instalação e Jogar

- A instalação com os arquivos oficiais foi exercitada em diretório temporário, incluindo extração, validação do SDK dos executáveis, publicação local, registro e resolução dos caminhos. O pacote de shaders do Sherex é validado por SHA-256 e fornece 158 arquivos. A inicialização verifica a presença de shader DXIL.
- Foram conferidos os hashes de 20 arquivos de dependências e quatro pacotes de distribuição. O preparador do Clancy calcula SHA-256 via .NET para dispensar o comando Get-FileHash e mantém a verificação de assinatura no Windows.
- O Clancy exige game_scarlett_master.exe. Um caminho inválido pode ser recuperado pela pasta configurada. A seleção no editor tem prioridade sobre outro projeto ativo. A biblioteca confere a GPU da instalação. Falhas recebem RA-RC-PLAY-001 ou RA-CLANCY-PLAY-001.
- O Radeon City recebe bindings.ini quando disponível e LARP_XESS_FG conforme a escolha de geração. O teste de lançamento substitui apenas a cópia temporária do motor por um processo controlado no Linux e confere os argumentos e a saída no log.

## Idiomas e cartões

O teste renderizou Perfil e as seis abas para ambos os projetos em pt-BR, en-US e es-ES sem janela física. Os catálogos contêm 1.568 chaves por idioma. A verificação estrutural encontrou zero chaves ausentes e zero erros de parâmetros. O idioma interno do jogo permanece independente.

Todos os 13 cartões mostram AMD - NVIDIA ou SOMENTE AMD conforme o registro. SOMENTE NVIDIA está previsto para um projeto exclusivo dessa marca. Clancy e VODKA indicam Intel Arc na linha inferior. KOVAK identifica AMD como experimental e MiniXS indica Windows x64. Os indicadores de memória e verificação permanecem separados.

## Evidências e limites

Passaram 325 testes Rust, inclusive os que exigem arquivos oficiais, com zero ignorados. As nove verificações de localização terminaram sem falha. A análise geral ainda aponta 25 divergências de tradução em chamadas existentes, dez notificações para revisão e dois textos candidatos em português e espanhol (MULTI CARD GLOW HOVER e Roaming / RunnerAuto). Detalhes técnicos, logs e mensagens do sistema podem aparecer no idioma de origem.

A compilação foi cruzada em Linux para Windows x64 GNU. Não houve execução do aplicativo em Windows, do PowerShell de preparação, da validação de confiança do Windows ou de uma partida real. Os testes não medem FPS, estabilidade, qualidade de imagem ou compatibilidade física com cada placa.

Para validar no Windows, instale em uma pasta separada, confira o destino e selecione o jogo. Altere um controle do Perfil e confira a mesma opção no editor após reabrir o app. Abra um preset com outro projeto ativo, use Jogar e confira o projeto e a opção Series S/X no log. Repita com cada GPU compatível e restaure o perfil personalizado ao final.
