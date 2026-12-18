# Modo de baixo consumo — RunnerAuto 0.2.42

## Quando está minimizado ou oculto na bandeja

- O RunnerAuto ativa `PROCESS_MODE_BACKGROUND_BEGIN` para reduzir prioridade de agendamento de CPU e I/O do próprio processo.
- No Windows 10 1709 ou posterior, também solicita EcoQoS por `SetProcessInformation(ProcessPowerThrottling)`, com `PROCESS_POWER_THROTTLING_EXECUTION_SPEED`. Se o Windows não oferecer suporte, a chamada falha sem impedir o modo de prioridade em segundo plano.
- Em repouso, o egui agenda um quadro de segurança a cada 60 segundos. Durante uma instalação ou consulta que já estava em andamento, o intervalo é de 5 segundos; durante a janela curta de detecção da inicialização do jogo, 2 segundos.
- Novas sondagens de conectividade não são iniciadas enquanto a janela está oculta. Ao restaurá-la, apenas tarefas locais são retomadas. As referências de benchmark vêm do JSON embutido e não iniciam tarefas de rede.
- O watcher de encerramento do PID usa espera do kernel no Windows e solicita um repaint quando o processo termina. Assim, o botão JOGAR/PARAR não depende de redesenho contínuo.
- A thread da bandeja aguarda mensagens do Windows e verifica o sinal de saída em intervalo de 2 segundos; isso mantém o menu responsivo e evita um loop de CPU ativo.

Ao restaurar a janela, o RunnerAuto desativa EcoQoS e encerra o modo de prioridade em segundo plano, exceto se o jogo ainda estiver ativo. Nesse caso, mantém as políticas de baixo consumo até o fim do jogo. Nenhuma prioridade, afinidade, resolução, upscaling ou qualidade do processo do jogo é alterada.

## Limites de medição

O uso de CPU e o indicador de energia variam conforme drivers, estado do Windows, tarefas que já estavam em andamento e o período usado pelo Gerenciador de Tarefas. EcoQoS é uma solicitação ao agendador/gerenciador de energia, não uma promessa de 0% de CPU. A memória residente também não é liberada enquanto o app precisa manter o ícone, estado e monitoramento.

---

# Modo de baixo consumo — RunnerAuto 0.2.33

## Auditoria do ciclo de vida

O RunnerAuto é um gerenciador desktop persistente: precisa continuar ativo para manter o botão **STOP**, detectar o encerramento do jogo e permitir restaurar a janela. O objetivo do modo de jogo é suspender o trabalho que não é essencial, não descarregar o aplicativo da memória.

### Quando o jogo está em execução

- **Prioridade do processo:** no Windows, o RunnerAuto solicita `PROCESS_MODE_BACKGROUND_BEGIN` somente para o próprio processo. Ao sair do modo de jogo, restaura a prioridade normal. Não altera prioridade, afinidade, resolução, upscaling, FPS ou qualidade do processo do jogo.
- **Rede:** sondagens de conectividade e consulta de catálogo ficam pausadas; as referências de benchmark são locais.
- **Armazenamento:** a medição de espaço e a varredura de diretórios para calcular uso/cache não são iniciadas durante o jogo. A varredura é retomada quando o jogo termina.
- **Saves:** a verificação automática da tela Instalados é suspensa enquanto o jogo está ativo; fora do jogo, o intervalo é de 60 segundos.
- **Processo do jogo:** com um PID conhecido, o RunnerAuto verifica sua existência a cada 30 segundos. O botão STOP continua acionável imediatamente; a atualização visual do estado de encerramento pode levar até esse intervalo.
- **Shaders e pipelines:** o `play.log` é consultado a cada 60 segundos, lendo somente os bytes acrescentados desde a última consulta. Cada consulta tem limite de 256 KiB por log.
- **Interface:** sem interação, a janela repinta a cada 30 segundos quando focada, 45 segundos quando não focada e 60 segundos quando escondida na bandeja. Cliques e mensagens do Windows acordam a interface imediatamente.
- **Bandeja:** o loop da thread da bandeja espera até receber uma mensagem do Windows ou por até 2 segundos para verificar o sinal de encerramento. Interações do ícone acordam a thread imediatamente.

### Fora do jogo

O monitoramento de processo fica em intervalo de 30 segundos quando não há inicialização em andamento. A varredura de armazenamento é feita em segundo plano no máximo a cada 10 minutos e também após operações que alteram instalações ou cache. O catálogo de releases é consultado na abertura do aplicativo ou por ação manual; as referências de benchmark são carregadas do JSON local. A reconexão e o fim do jogo não disparam verificações de versões automaticamente.

## Logs e falhas

O launcher `.bat`/`.cmd` é iniciado por `cmd.exe`, com saída padrão e erros redirecionados para `<RunnerAuto>/logs/<id>-launch.log`. O RunnerAuto não inicia diretamente `powershell.exe` ou `pwsh.exe` para executar o jogo; se o Gerenciador de Tarefas mostrar PowerShell, a origem exata deve ser conferida na árvore de processos do Windows, pois o processo pode ter sido iniciado pelo launcher do jogo ou por outro componente.

Quando o processo filho termina com erro, o RunnerAuto preserva o código decimal e hexadecimal, o status do `cmd.exe`, o tempo de execução, o launcher, a instalação, a GPU registrada, o estado do marcador de compilação e os recortes finais do `play.log` (até 60 linhas por arquivo). São verificados `<projeto>/logs/play.log` e `<projeto>/bin/logs/play.log`. A leitura de cauda de qualquer log é limitada a 2 MiB.

O código `-2005270523` equivale a `0x887A0005`, `DXGI_ERROR_DEVICE_REMOVED`. Esse HRESULT sinaliza que o dispositivo gráfico foi removido/perdido, mas não identifica sozinho o motivo interno e não prova que a compilação de shaders foi a causa. Consulte [docs/DIAGNOSTICOS.md](DIAGNOSTICOS.md) para os códigos e passos de investigação.

## Limites e expectativa de recursos

O modo de segundo plano reduz principalmente CPU, I/O e repintura desnecessária. Não é tecnicamente possível garantir uso literalmente zero enquanto o RunnerAuto permanece aberto e mantém STOP e monitoramento. A memória do processo continua residente; a redução de repaints e tarefas periódicas não descarrega o executável da RAM.

O uso deve ser medido por processo (`RunnerAuto.exe`) e não apenas pelo grupo de processos do Gerenciador de Tarefas, que pode somar subprocessos. A execução do launcher usa `cmd.exe`; a origem de qualquer PowerShell deve ser verificada pela árvore de processos antes de atribuir seu consumo ao RunnerAuto.


## Organização de projetos por GPU (0.2.33)

Todas as instalações LARP ficam agrupadas pela GPU dentro de `Ports/`:

- AMD: `Ports/AMD/LarpAMD-Windows-AMD/`, `Ports/AMD/LarpCity-Windows-AMD/` e builds AMD do LarpCity Neo quando publicadas.
- NVIDIA: `Ports/NVIDIA/LarpCity-Windows-NVIDIA/` e demais builds NVIDIA compatíveis.
- MiniXS é instalado em `Ports/AMD/MiniXS/<instalação>/` ou `Ports/NVIDIA/MiniXS/<instalação>/`, de acordo com a GPU detectada. VODKA exige AVX2 e fica em `Ports/NVIDIA/VODKA/<instalação>/` ou `Ports/AMD/VODKA/<instalação>/`. NVIDIA usa DLSS; Radeon RDNA2+ usa FSR em caráter experimental e recebe apenas releases estáveis v0.7.0+.

Novas instalações já usam a categoria correta. Na inicialização, o RunnerAuto migra automaticamente instalações LARP antigas da raiz e as que estavam diretamente em `Ports/`, mantendo IDs, saves, configurações, marcadores e manifestos. Pastas que já estão em `Ports/AMD/` ou `Ports/NVIDIA/` não são movidas novamente. Em colisões, o conteúdo existente é preservado e o caminho migrado recebe sufixo `-legacy-N`. Os downloads permanecem em `Download/ports/<GPU>/<projeto>/<release>/`.



## Verificação de versões

O catálogo de releases só é consultado durante a abertura do RunnerAuto ou quando o usuário aciona **Verificar updates**. Reconexão de internet, restauração da bandeja e temporizadores não iniciam novas consultas de versão. A sondagem de conectividade usa um endpoint neutro (`/zen`), sem consultar releases.


## Memória e carregamento de interface

A interface nativa seleciona o renderer Glow explicitamente; as imagens dos cards são decodificadas sob demanda, reduzidas e mantidas em cache LRU limitado. A meta de 30 MB é uma referência de otimização, não um limite garantido: o working set varia conforme Windows, driver gráfico, fontes e dados carregados.
