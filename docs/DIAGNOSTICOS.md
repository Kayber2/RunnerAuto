# Diagnóstico e códigos de erro — RunnerAuto 0.2.33

## RA-GPU-001 — Dispositivo gráfico DirectX perdido ou redefinido

O código aparece quando o processo do launcher/jogo termina com um dos HRESULTs DXGI conhecidos:

| HRESULT | Constante | Interpretação |
|---|---|---|
| `0x887A0005` | `DXGI_ERROR_DEVICE_REMOVED` | A placa foi fisicamente removida ou ocorreu uma atualização do driver; também pode aparecer quando a disponibilidade do adaptador muda ou o dispositivo é redefinido. |
| `0x887A0006` | `DXGI_ERROR_DEVICE_HUNG` | O dispositivo falhou após receber comandos gráficos malformados do aplicativo. |
| `0x887A0007` | `DXGI_ERROR_DEVICE_RESET` | O dispositivo Direct3D foi redefinido. |
| `0x887A0020` | `DXGI_ERROR_DRIVER_INTERNAL_ERROR` | O driver reportou um erro interno. |

**Importante:** um HRESULT de dispositivo perdido não identifica sozinho a causa raiz. Ele não prova que shader/pipeline compilation causou o encerramento. Para saber o motivo interno exato, o próprio jogo/runtime precisa registrar o resultado de `GetDeviceRemovedReason` antes de liberar o dispositivo Direct3D. O RunnerAuto não tem acesso ao objeto Direct3D interno do jogo e não pode recuperar esse detalhe depois que o processo termina.

### Diagnóstico recomendado

1. Abra o log do launcher em `<RunnerAuto>\logs\<id>-launch.log`.
2. Procure os trechos dos logs internos em `<projeto>\logs\play.log` ou `<projeto>\bin\logs\play.log`.
3. Abra o **Monitor de Confiabilidade** do Windows (`perfmon /rel`) e confira a hora exata da falha. Procure eventos de hardware/Windows relacionados ao driver gráfico ou `LiveKernelEvent`.
4. No **Visualizador de Eventos**, confira os eventos do sistema na mesma hora, incluindo reinicialização ou falha do driver AMD/NVIDIA.
5. Registre a versão do driver, temperatura e clocks observados, configurações de overclock/undervolt e se overlays/gravadores estavam ativos. Altere uma variável por vez ao testar.

No caso do código decimal `-2005270523`, a conversão para hexadecimal é `0x887A0005`, portanto a classificação correspondente é `DXGI_ERROR_DEVICE_REMOVED` / `RA-GPU-001`. A documentação da Microsoft descreve esse HRESULT como dispositivo removido e recomenda consultar `GetDeviceRemovedReason` antes de liberar o dispositivo para obter a causa específica: [DXGI_ERROR](https://learn.microsoft.com/pt-br/windows/win32/direct3ddxgi/dxgi-error) e [Handling device-removed scenarios](https://learn.microsoft.com/pt-br/windows/uwp/gaming/handling-device-lost-scenarios).

## RA-FOLDER-001 / RA-FOLDER-002 — Estrutura e migração de pastas

- `RA-FOLDER-001`: o RunnerAuto não conseguiu criar a estrutura de diretórios selecionada. Confirme a unidade, permissões de escrita e espaço disponível.
- `RA-FOLDER-002`: a organização de projetos legados falhou. O app migra motores de `Engines/` e os layouts antigos `Ports/MiniXS/` / `Ports/VODKA/` para `Ports/AMD/MiniXS/`, `Ports/NVIDIA/MiniXS/`, `Ports/AMD/VODKA/` ou `Ports/NVIDIA/VODKA/`. MiniXS e VODKA usam a GPU detectada; VODKA em AMD requer Radeon RDNA2+ e release estável v0.7.0+. Instalações LARP também são separadas em `Ports/AMD/` ou `Ports/NVIDIA/`, conforme a GPU. A migração considera pastas antigas na raiz e diretamente em `Ports/`. Feche processos que possam manter os arquivos abertos e verifique as permissões. Os registros, IDs, saves e manifestos são preservados; conflitos recebem nomes `-legacy-N` em vez de sobrescrever destinos existentes.

## RA-GAME-006 — Encerramento inesperado do jogo

O RunnerAuto acompanha o processo principal associado ao projeto em execução. Quando o processo termina, o aplicativo verifica o código de saída do Windows e os logs da sessão. Encerramentos normais (código `0`) não geram alerta. O modal é exibido quando há código diferente de zero ou quando o log contém um sinal explícito de falha, como exceção não tratada, perda do dispositivo gráfico, falta de memória ou falha/timeout de compilação de shaders e pipelines.

Na primeira inicialização, o RunnerAuto também informa quando não conseguiu confirmar o marcador de conclusão de shaders/pipelines do LARP antes do encerramento. A ausência do marcador não é tratada isoladamente como prova de travamento: ela é apresentada apenas como contexto para o diagnóstico.

O modal tranquiliza que o encerramento não significa necessariamente que a instalação ou os arquivos do jogo estejam danificados e oferece **Tentar novamente** para iniciar o mesmo projeto com o modo/perfil anterior. Quando os logs oferecem evidência específica, o motivo aparece no texto principal; o restante dos registros fica em **Ver detalhes técnicos**. O log do launcher/CLI e, no LARP, `logs/play.log` ou `bin/logs/play.log` são preservados para investigação.

Para reduzir falsos positivos em CLIs que mantêm logs entre execuções, o RunnerAuto marca o começo de cada nova sessão e avalia somente as linhas da sessão atual. Se a janela do jogo permanecer congelada sem que o processo termine e sem que o próprio runtime registre um erro/timeout, esta versão não encerra o jogo nem classifica o caso como crash: uma compilação longa pode parecer parada temporariamente, e fechar o processo com base apenas nisso poderia interromper uma compilação válida.

## RA-GAME-007 — Falha de execução do launcher

O launcher terminou com um código diferente dos HRESULTs gráficos conhecidos. O RunnerAuto tenta capturar também um `exit <código>` explícito no final da saída do script, preserva o código decimal/hexadecimal e trechos do launcher/runtime, mas não atribui uma causa sem evidência suficiente.

## RA-UNKNOWN-001 — Erro sem classificação específica

Fallback da interface quando um caminho de erro legado não informa um código `RA-*`. Novos fluxos devem usar um código específico e evitar esta classificação genérica.

## Pastas de log

- `<RunnerAuto>\logs\`: saída capturada do launcher e bloco diagnóstico do RunnerAuto. A saída é anexada ao log depois que o processo filho termina; quando o script imprimir `exit <código>`, esse valor é tratado como código efetivo mesmo se `cmd.exe` devolver sucesso.
- `<projeto>\logs\play.log`: log interno do runtime quando essa build utiliza a pasta `logs` na raiz do projeto.
- `<projeto>\bin\logs\play.log`: caminho alternativo usado por outras builds.

O RunnerAuto limita a leitura de cada trecho final a 2 MiB para evitar carregar logs grandes inteiros na memória. A saída do launcher e o `play.log` são registros diferentes; a ausência de um deles não significa que o outro esteja vazio.
