# RunnerAuto 1.3.7 r25 — Benchmarks

A tela usa o mesmo código egui no Linux e no Windows. A captura continua com MangoHud e PresentMon, respectivamente. O relatório técnico anterior permanece disponível. O catálogo estático de benchmarks não alimenta o histórico local.

## Como interpretar as sessões

- O contador inclui o histórico carregado. São necessários 30 segundos e uma média válida para entrar no ranking. O histórico mantém as sessões excluídas da classificação.
- O cálculo usa os valores originais de FPS. A média pesa 60% e o 1% low pesa 40%. Sem um 1% low válido, vale a média e os indicadores de estabilidade e travadas mostram um traço.
- Travadas fortes têm prioridade se a razão for menor que 35%. Fora desse caso, as faixas de fluidez começam em 55 e 30 FPS.
- A comparação usa B menos A. Uma configuração ausente não indica que a opção estava desativada. A versão 2 do histórico aceita a versão 1 e não preenche lacunas com as preferências atuais.
- Limpar afeta todos os projetos e GPUs, inclusive sessões pendentes, mesmo com filtro ativo. Há confirmação antes da exclusão.
- A exportação usa uma seleção explícita de campos e datas UTC. O hardware fica desmarcado por padrão. Confira a prévia e o recorte antes de compartilhar. No Windows e no X11, o recorte parte da prévia visível do aplicativo. No Wayland, o portal pode mostrar outras janelas ou o desktop. O recorte é salvo localmente e nenhuma imagem é enviada pelo aplicativo.

## Verificações

- Linux x86_64 com Cargo e dependências travadas. Foram aprovados 463 testes do binário e 1 da biblioteca. Sete testes ignorados dependem de arquivos oficiais, downloads externos ou de um CSV real do MangoHud. Nenhuma falha.
- Cobertura de pontuação e ordenação, migração de versão, preservação de histórico, filtros, diferenças e ausências, limiares de diagnóstico, leitura de CSV, JSON e CSV de saída, PNG decodificável, exclusão de campos privados e codificação de links. O teste de links não abre serviços externos.
- Catálogos pt-BR, en-US e es-ES com 2.116 entradas cada. Validação estrutural e auditorias de localização sem erros.
- Windows x64 GNU em compilação cruzada, incluindo os binários de teste com `cargo test --locked --no-run`. O Wine abortou com `free(): invalid pointer` antes de iniciar os testes. A equivalência de execução com Windows nativo não foi verificada.

## Comparação visual

As imagens de [benchmarks-r25](benchmarks-r25/) são da página isolada em Xvfb com renderização por software. Os dados de teste foram injetados temporariamente apenas para as capturas. Nenhum registro de exemplo é instalado. Os nomes indicam largura em pixels, escala e aba (0 Ranking, 1 Histórico, 2 Comparar). A altura foi de 860 px. As três larguras foram avaliadas em 100%, 125%, 150%, 175% e 200%.

Em relação à referência, os nomes, datas e resultados dependem do histórico. A linha de diagnóstico explicita a falta de 1% low. O acesso ao relatório técnico preserva os recursos anteriores. Em larguras pequenas a barra ocupa mais linhas, a lista fica acima do detalhe e as tabelas permitem rolagem horizontal. A versão do aplicativo continua 1.3.7.

## Limites

Não houve partida real, captura ao vivo com PresentMon ou MangoHud, sessão Wayland com portal ativo nem validação física de DPI no Windows. O ambiente X11 sem portal permitiu verificar a mensagem de indisponibilidade. Não houve teste de ponta a ponta da área de transferência, dos diálogos nativos, do envio de mensagens ou dos recortes em cada sistema.

## Artefatos

O instalador Linux foi verificado, instalado em uma pasta pessoal temporária e aberto em Xvfb. O arquivo instalado foi comparado byte a byte com o binário de release. A desinstalação removeu o executável. O ZIP do Windows contém o executável x64 e seu SHA-256.

| Arquivo | SHA-256 |
| --- | --- |
| RunnerAuto-1.3.7-Linux-r25-x86_64.run | `2873bc3e8430d05d5bf86addb96d7d26257d281c49519d4f2093f0cff622be15` |
| RunnerAuto-1.3.7-Windows-r25-x64.zip | `b981d80bf8acea5d70b187775c582e9344ae77ef0ea05bbeafb21eb0190fc1be` |
| RunnerAuto.exe | `b6a60be4c7e94df5dd7e9bbeec3878a3afec1a127225630a8d79a5cc219823c5` |
