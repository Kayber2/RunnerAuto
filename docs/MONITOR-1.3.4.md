# RunnerAuto 1.3.4 | Monitor de desempenho

## Primeira partida

1. No Windows x64, abra **Hardware** e clique na engrenagem de **Monitoramento**.
2. Com o jogo fechado, use **Instalar / reparar e testar ETW**. O botão verifica o coletor e tenta iniciar uma sessão ETW de um segundo. Esse diagnóstico não gera um resultado de FPS.
3. Confira **Monitorar desempenho** e **Exibir FPS ao vivo** antes de usar **Jogar**. Ambos começam ativados nas novas configurações. As demais opções valem para a próxima partida. Desligar o monitor durante uma captura encerra a medição.
4. Ao fechar o jogo, aguarde a consolidação. Selecione o mesmo projeto para ver a última sessão, a versão, a GPU detectada e a duração. O histórico mantém as sessões anteriores. Se a tentativa falhar, confira a data do último registro válido.

A captura e a exibição ao vivo começam ativadas nas novas configurações; escolhas salvas são preservadas. O monitor usa o PresentMon Console 2.3.1 x64, da Intel, com licença MIT em [LICENSES](../LICENSES/PresentMon-2.3.1.txt). O [binário oficial](https://github.com/GameTechDev/PresentMon/releases/tag/v2.3.1) fica incorporado ao executável e é verificado em disco antes do uso. O primeiro uso instala o coletor localmente. O SHA-256 esperado é 364e5d98d4d134bd54dd25c22ed2ca2f4883f8bc3ed6502bee0c151e3436d30c. A captura dispensa rede, overlay, alteração do jogo e injeção de DLL. No Linux é possível consultar o histórico. A captura requer Windows x64.

## Leitura dos resultados

O PresentMon processa eventos de apresentação do sistema. O RunnerAuto filtra em memória os PIDs da árvore iniciada e usa as pastas do projeto como alternativa. Descarta auxiliares conhecidos. Entre até 32 combinações de processo e swap chain, usa a que tem mais intervalos válidos. São necessários pelo menos dois intervalos e um segundo acumulado. A identificação é heurística. Se o jogo trocar a cadeia de apresentação, os dados exibidos correspondem à cadeia dominante. O monitor não grava o fluxo CSV.

- **FPS médio** divide o número de intervalos por sua duração total em segundos. **Frametime** é a média dos intervalos positivos entre chamadas Present. Os números medem apresentações da aplicação. O que aparece fisicamente no monitor pode variar com a geração de quadros e o modo de exibição.
- **FPS máximo** é o maior FPS entre janelas consecutivas completas de pelo menos um segundo. O valor ao vivo usa a última janela completa e é atualizado a cada dois segundos.
- **1% Low** usa mil dividido pela média em ms do 1% de intervalos mais lentos, arredondando a quantidade para cima. Exige 100 intervalos. O histograma limitado usa médias por faixa, com resolução de 0,1 ms até um segundo e faixas mais largas para pausas longas.
- **RAM e VRAM** representam os maiores valores amostrados a cada dois segundos para o processo selecionado. A RAM é o conjunto de trabalho residente. A VRAM soma os contadores de memória dedicada do processo nos adaptadores. Picos muito breves podem escapar. No JSON os campos com sufixo _mb usam MiB e o painel mostra GiB.
- A GPU vem da detecção do RunnerAuto. Em máquinas híbridas ela pode diferir da GPU de renderização. O perfil usa os arquivos de configuração disponíveis e a seleção do motor. Sobrescritas externas podem mudar o comportamento real. Dados ausentes ficam nulos, inclusive a versão do driver.
- O gráfico usa a sessão completa mais recente de cada uma de até seis versões com a mesma GPU e configuração registrada. Exige resolução, perfil gráfico, upscaling e geração de quadros conhecidos. Compare também o mesmo trecho do jogo.

## Histórico e recuperação

Na instalação padrão, os arquivos ficam em C:\Games\RunnerAuto\Monitor\FPS\AMD, NVIDIA ou INTEL. Se a raiz mudar, a pasta acompanha a raiz configurada. UNKNOWN mantém dados de fabricante não identificado separados. Cada projeto tem um JSON, por exemplo AMD\vodka.json, com a versão dentro de cada sessão. O painel Hardware não exibe mais as referências manuais do arquivo data/benchmarks.json.

Na primeira inicialização desta atualização, o conteúdo existente de `Monitor\FPS` é removido uma única vez. Não há migração dos históricos anteriores. A conclusão fica registrada em `%LOCALAPPDATA%\RunnerAuto\State`, fora de `Monitor`; nenhum arquivo de controle permanece dentro de `Monitor` ou `FPS`. O marcador visível deixado pela primeira implementação é adotado e removido sem apagar sessões novas. As novas sessões capturadas depois da limpeza são mantidas nas próximas inicializações. A limpeza respeita a raiz configurada e, na instalação padrão, atua somente em `C:\Games\RunnerAuto\Monitor\FPS`.

Abra o histórico para consultar cartões dos registros mais recentes primeiro. Cada cartão reúne versão, data, duração, estado, perfil, GPU e as seis métricas. O conteúdo se adapta à largura do painel e é paginado em grupos de cinco. O atalho **Pasta de monitoramento** fica na engrenagem, junto aos controles.

A preferência de retenção vale por projeto e fabricante. O padrão é 100 sessões. As alternativas são 30, 500 ou ilimitado. A redução remove as mais antigas na próxima gravação. Faça uma cópia antes de reduzir o limite. O modo ilimitado aumenta o custo de leitura e gravação do arquivo acumulado.

Com recuperação ligada, o monitor salva um resumo a cada 60 segundos quando há dados suficientes. Ao reabrir o app, o último resumo disponível é recuperado sem duplicar o registro. Uma queda antes da primeira gravação pode perder toda a sessão. O arquivo temporário e o destino ficam na mesma pasta para substituição atômica. Um histórico ilegível é preservado e deve ser conferido antes de novas gravações.

## Diagnóstico e validação local

- Se a prova ETW falhar, confira se a conta tem permissão para iniciar sessões ETW, se existe outra captura em andamento e se a pasta permite gravação. Repita o teste pela engrenagem. O aplicativo não altera permissões do sistema.
- Se apenas a VRAM ficar vazia, verifique a disponibilidade do contador GPU Process Memory / Dedicated Usage no Windows. As outras medições podem funcionar de forma independente.
- Para verificar o impacto, repita o mesmo trecho com captura desligada e ligada, mantendo driver, resolução, geração de quadros e perfil. Compare FPS e consumo do conjunto RunnerAuto + PresentMon. Teste também JOGAR, PARAR, saída pelo jogo, minimização, bandeja e reinício. A compatibilidade por port e o custo real dependem desses testes em Windows.
