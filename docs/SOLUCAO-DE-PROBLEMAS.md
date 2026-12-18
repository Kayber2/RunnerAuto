# Solução de problemas

## O catálogo não carrega

Confira a conexão com a internet, o firewall e se o repositório upstream continua disponível. Use a ação de atualizar versões. Se o repositório tiver sido removido ou estiver privado, o RunnerAuto não consegue consultar novas releases.

## SHA-256 ausente

A release não publicou um digest SHA-256 compatível na API nem um arquivo de checksum reconhecido. Com a validação ativada, o RunnerAuto apresenta um aviso, prossegue sem recibo e não mostra o selo de integridade. Confirme que o arquivo foi obtido de uma página oficial antes de decidir continuar.

## SHA-256 divergente

O hash do arquivo não corresponde ao valor publicado. Não force a instalação. Exclua o arquivo e tente baixar novamente a partir da release oficial. Se persistir, reporte o problema ao mantenedor do projeto.

## Jogo não encontrado

Configure **Pasta do Game** na tela Instalados. Selecione a pasta que contém `game_scarlett_master.exe`; não selecione somente a pasta do launcher ou projeto.

## GPU ou sistema incompatível

Confira os requisitos no upstream. VODKA exige Windows x64 e AVX2; aceita NVIDIA e AMD Radeon RDNA2+ experimental. Em AMD, o catálogo libera somente releases estáveis v0.7.0 ou posteriores e o adaptador usa FSR; em NVIDIA, usa DLSS. Sherex AMD e JAXE são direcionados a AMD, e JAXE exige Radeon RX 6000 ou mais recente. Builds Neo podem ser experimentais.

## Setup/arquivo manual não é aceito

Confirme que selecionou o arquivo esperado pela integração (por exemplo, `MiniXS.exe`, `vodka-win64.zip` ou ZIP oficial do Sherex AMD). Mantenha o arquivo `.sha256` ou manifesto ao lado do pacote quando o upstream fornecer checksum.

## Repositório indisponível / takedown

O RunnerAuto pode bloquear novas instalações quando o repositório upstream não está mais disponível. Ele não substitui o pacote removido por cópias de terceiros e não apaga automaticamente uma instalação local já existente.

## Diagnóstico

Abra a central Ajuda/Diagnóstico no aplicativo para ver códigos e detalhes. Ao compartilhar logs, remova nomes de usuário, caminhos privados e quaisquer informações pessoais.


## DXGI_ERROR_DEVICE_REMOVED / processo preso

`DXGI_ERROR_DEVICE_REMOVED` (`0x887A0005`) indica que o dispositivo gráfico foi removido/suspenso; o código sozinho não prova que a compilação de shaders foi a causa. Preserve o log do motor e confira os registros do driver/GPU. O RunnerAuto deve liberar o estado da sessão quando o launcher falhar, quando o processo real terminar ou quando a janela de detecção expirar. Depois disso, o botão de iniciar deve ficar disponível sem reiniciar o aplicativo.

O botão PARAR encerra a árvore do launcher e os PIDs do jogo detectados por meio do sistema operacional em uma thread de trabalho. Durante até 12 segundos, o RunnerAuto procura novos processos na pasta configurada, encerra cada nova raiz detectada e aguarda uma janela sem novos processos antes de limpar o estado. A interface permanece responsiva. Encerramentos iniciados pelo usuário não são classificados como falha de inicialização, mesmo quando o launcher fecha alguns instantes depois. Se o Windows ainda informar processo ativo, o RunnerAuto mantém a sessão marcada e apresenta os PIDs que não conseguiu encerrar.

## JAXE — ERROR_INVALID_HANDLE (6)

Se a criação do processo falhar com erro 6 ao abrir um novo console, o RunnerAuto repete a tentativa sem `CREATE_NEW_CONSOLE` e com novos handles para os logs. Consulte `logs/runnerauto-jaxe-launch.log`.

## MiniXS — D3D12Core.dll ausente

O RunnerAuto tenta provisionar o Agility SDK automaticamente antes de iniciar o jogo: executa `MiniXS.exe get-d3d12` e, se o DLL não aparecer, tenta `get-d3d12 --dir <pasta do executável>`. Em seguida procura `D3D12Core.dll` no pacote e normaliza para `D3D12\D3D12Core.dll`. O resultado e a saída das duas tentativas ficam em `logs/runtime-setup.log`.

## Botão PARAR durante a inicialização

Enquanto o launcher ainda está preparando o processo e o RunnerAuto não recebeu um PID/handle rastreável, o controle mostra **Iniciando...** e não oferece PARAR prematuramente. Assim que o processo é anexado à sessão, PARAR fica disponível e encerra a árvore do launcher/jogo. Isso evita finalizar uma sessão vazia antes de o launcher criar um processo órfão.
