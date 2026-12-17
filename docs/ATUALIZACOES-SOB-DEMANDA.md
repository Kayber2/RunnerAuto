# Atualizações sob demanda

O RunnerAuto consulta o catálogo de releases em dois momentos:

1. Uma vez durante a abertura do aplicativo.
2. Quando o usuário aciona **Verificar updates** na área de versões.

Não há atualização automática do catálogo quando a conexão retorna, quando a janela é restaurada da bandeja ou por temporizador. A sondagem de conectividade continua independente e usa `https://api.github.com/zen`; ela não consulta releases nem verifica versões.

As referências exibidas no HUD são carregadas localmente de `data/benchmarks.json` e não dependem de conexão. Para atualizar os números, o arquivo-fonte deve ser editado e o aplicativo reconstruído. A consulta de rede é usada para o catálogo de releases e conectividade, não para esses benchmarks.

## Fluxo de chamadas

- Inicialização: `refresh_catalog()` consulta as versões publicadas.
- Botão de verificação: `refresh_catalog()` sob ação explícita.
- Referências de benchmark: carregamento local de `data/benchmarks.json`, sem chamada de rede.
- Reconexão de rede: atualiza apenas o estado/status de conectividade.
- Restauração da bandeja: retoma tarefas locais, sem consultas remotas.
