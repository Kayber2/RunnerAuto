# Histórico de alterações

## [1.3.9] - 2026-12-23

### Revisão final de distribuição
- Corrigido o teste responsivo do cabeçalho para verificar o rótulo visual completo no modo desktop; no modo compacto, as abas mantêm o nome acessível e a dica ao passar o ponteiro.
- Corrigido o literal de traço para `f32` explícito.
- Corrigida a expectativa do teste de exportação de saves para respeitar o idioma PT-BR (`Salvar`), evitando falso negativo por rótulo em inglês.
- Anonimizados caminhos locais e identificadores de perfil exibidos na demonstração de importação de saves; quadros, duração e sequência da animação foram preservados.
- Generalizados os caminhos pessoais nos logs de build, sem remover os registros.
- Alinhadas traduções divergentes e adicionadas quatro chaves ausentes nos catálogos PT-BR, inglês e espanhol.
- O inventário de privacidade, mídia e pendências de licenças está em `docs/REVISAO-PRIVACIDADE-MIDIA-1.3.9.md`.

### Projetos
- Execução direta do Larp More Better 0.8.1 e do Victory Bogdy 3.1.0 com Perfil, editor de presets, saves e cache integrados.
- Validação de `bin/legal/LICENSE.txt` no Larp e do ZIP multipartes do Victory. A pasta de instalação só é criada depois de validar o pacote.

### Linux e Proton
- Larp More Better e Victory Bogdy podem ser iniciados via GE-Proton em caráter experimental; não há declaração de suporte Linux nativo pelos upstreams.
- GE-Proton permanece como runtime automático. O Perfil reconhece Proton-CachyOS, Proton-EM, Proton 11.0-3 e Proton Experimental quando instalados, e pede confirmação antes de salvar uma escolha manual.
- UMU-Proton deixa de aparecer como runtime selecionável; o wrapper `umu-run` continua sendo usado para iniciar Proton no Linux.

### Compatibilidade e créditos
- Créditos, licenças, requisitos e hashes publicados dos dois projetos foram documentados em `LICENSES/PORTS-AUTORES.md`.

### Correções
- Corrigida a paleta dos selos de Larp More Better e Victory Bogdy na Home, cobrindo os dois novos cartões na compilação.
- Declarados explicitamente como `f32` os pesos de traço do HUD animado, removendo avisos de inferência numérica futura.

### Interface
- Onda digital pontilhada no carrossel sem benchmarks, com estado estático quando a coleta está desligada e reação a amostras reais de FPS.
- Removidos os indicadores vazios de recorde, progresso e telemetria do carrossel.
- Reativado o brilho individual nas três colunas da Home e nos cartões de monitoramento; aplicado aos blocos de métricas de Benchmarks e à página Sobre.
- Brilho localizado no ponteiro para reduzir a iluminação de grandes superfícies.

- Barra de título e contorno nativo do Windows em preto OLED no tema escuro; correção do fundo da janela e das superfícies em ambos os temas.
- Capa de Instalados com motivo sem fundo opaco, paleta adaptativa, texto legível e versão reposicionada.
- Botão Jogar com as mesmas dimensões, tipografia e ícone nos estados disponível e bloqueado.
- Histórico de Benchmarks com gráfico compacto de sessões recentes, seleção sincronizada e lista responsiva.
- Comparação com sessões A/B identificadas, diferenças absolutas e percentuais, barras relativas e grupos de configurações e hardware.
- Exportação PNG 1600×900 inspirada no Nothing Design, com temas claro/escuro, prévia por sessão e frametime medido quando disponível.
- Registro das amostras reais de frametime dos últimos 31,5 s de captura; históricos antigos sem curva permanecem compatíveis.
- Complementadas as traduções do painel Benchmarks e da página de versões nos três idiomas.

---


## [1.3.8] - 2026-12-21

- Linux: o build gera um instalador `.run` por usuário com verificação SHA-256 interna, entrada no menu de aplicativos, ícone e atalho na área de trabalho configurada.
- Publicador: a release inclui o instalador Linux `.run`, o executável nativo e o checksum conjunto; a validação confirma o nome, o hash, os tamanhos e os assets remotos.
- CI: teste de integração instala e desinstala em um HOME temporário com espaços e aspas, verifica o menu, o ícone e o atalho, e confirma que configurações alheias são preservadas.
- Home: barra do carrossel exibe somente os segmentos, sem nomes sob as barras; nomes completos continuam acessíveis ao passar o mouse. O HUD sem dados sinaliza “Transição do carrossel · animando” durante a troca e mantém o radar/varredura ativos.
- VODKA RDNA: repositório e versões migrados para GTA HUB; a consulta de releases prioriza o espelho Forgejo e as referências públicas não apontam mais para o repositório GitHub.

- Benchmarks reúne Ranking, Histórico e Comparar. O filtro por projeto funciona com as sessões gravadas nas diferentes GPUs.
- O perfil no início da sessão registra as opções disponíveis. Os históricos antigos continuam legíveis e não recebem configurações atuais.
- A prévia de compartilhamento permite escolher sessão, projeto ou tudo e incluir hardware opcionalmente. Há opções de texto, links, cartão PNG, recorte de área, CSV e JSON.
- A limpeza de todos os benchmarks exige confirmação. A falta de um marcador de inicialização deixou de apagar o histórico.
- Instalados reúne busca, pasta global e backup na barra superior. A lista e o painel do projeto têm rolagem independente e se empilham em janelas estreitas.
- Localizar procura o executável em segundo plano. Se houver mais de uma pasta, o usuário escolhe qual aplicar.
- O painel diferencia atualização disponível, verificação SHA-256 e projeto ativo. O menu reúne as ações suportadas por cada projeto.
- O backup JSON inclui configurações portáteis do PengVIn no Linux. Saves continuam com importação e exportação separadas.
- Brilho do ponteiro com alcance de 220 px na biblioteca e suporte à redução de movimento.
- Windows e Linux: desinstalação remove os downloads da release/GPU correspondente, com poda de pastas vazias; preserva outras versões, GPUs e vínculos externos.
- PengVIn: botão Cache abre o modal compartilhado de revisão e limpeza, incluindo o cache XDG nativo, com confirmação e proteção de pastas de dados.
- PengVIn: FOV e demais campos inteiros identificados pelo esquema são serializados como inteiros; valores integrais de presets anteriores são normalizados antes do lançamento e da exportação.
- PengVIn: aguarda o nó Radicle, usa até três checkouts separados em caso de falha de clone, conserva o log e oferece nova tentativa de instalação.
- Linux · PERFIL permite escolher Proton por projeto. PengVIn indica execução nativa.
- VODKA e LarpCity priorizam GE-Proton da série 11 a partir da revisão 16. Os demais projetos mantêm a preferência automática por GE.
- Escolhas manuais usam prefixos separados. Instalação, reparo e execução dos motores gerenciados consultam a mesma preferência. Os logs registram PROTONPATH e WINEPREFIX quando definidos pelo RunnerAuto.
- Linux · O PERFIL do PengVIn agora mostra preset do motor, modo janela, upscaling, modo de upscaling, gerador de quadros, geração de quadros e limite de FPS.
- O preset gráfico fica apenas no topo. A engrenagem mantém os ajustes detalhados. As opções rápidas usam o mesmo esquema TOML, as dependências e a gravação do editor.
- Linux · O seletor de preset do PengVIn fica à esquerda de JOGAR e acompanha o PERFIL. Os controles indisponíveis e o botão PARAR usam o padrão dos demais projetos.
- O log interno abre no canto inferior esquerdo, com tamanho limitado, rolagem e abas minimizáveis que acompanham o progresso dos shaders.
- PARAR aguarda o encerramento da raiz antes da limpeza dos processos restantes. Uma interrupção voluntária conclui a sessão sem marcar falha. Erros reais de inicialização e de preparação continuam visíveis.

## [1.3.7] - 2026-12-20

- Carrossel infinito na Home com seleção após o movimento, filtros, atalhos, arrasto, roda e controles segmentados.
- Preferências para galeria simples, reprodução automática opcional e intervalo. O modo de movimento reduzido impede a reprodução automática.
- StivenLVDK de Stiven Melo no catálogo do Windows. Instalação do ZIP completo, seleção de núcleo por GPU, presets, saves e cache. AMD experimental.
- Créditos, links e licenças de PengVIn e StivenLVDK nos READMEs em português, inglês e espanhol.
- A tela Sobre calcula a quantidade de fontes pelo catálogo. Os controles do carrossel têm traduções próprias nos três idiomas. O monitor exibe detalhes de erro ao passar o mouse sobre o aviso.
- Ranking global pela melhor pontuação por projeto da mesma marca de GPU. Top 10, sessões por projeto e piores resultados em abas separadas.
- Histórico e ranking com resolução base, saída, modo de upscaling e geração de quadros. O símbolo ≈ indica uma estimativa da escala nominal, sem medição da resolução dinâmica.
- XeSS 2× nos presets compatíveis, inclusive os quatro experimentais. LarpCity, LarpNeo e MiniXS usam FSR 2×. Personalizada preserva a seleção manual.

- Histórico com dados em colunas, seis métricas na mesma linha em janelas largas e detalhes técnicos expansíveis.
- Última sessão em três cartões com duração e atalho para o histórico.
- Editor com marcadores maiores, espaço lateral para presets e navegação direta entre o topo e o fim.
- Monitor desligado com desfoque e tons de cinza. Seletor branco no tema claro.

- Histórico com CPU e versões de arquivos DLL reconhecidos no processo medido.
- Contagem de parâmetros por projeto e restauração de ajustes avançados ao sair dos perfis experimentais.
- Novo preset Nativo e ajustes dos perfis experimentais por compatibilidade.
- Revisão do histórico de sessões, classificação, painel de perfil e tema claro.
- Ajustes de rolagem, marcadores e navegação no editor.

## [1.3.6] - 2026-12-19

- Revisão do editor de configurações: alinhamento da navegação por abas e presets, busca redesenhada, cantos e alturas consistentes, títulos das opções no verde da interface e seletor com marcador de seleção mais visível.
- Ajuste fino do editor: busca mais baixa e compacta alinhada à direita, espaço reservado às abas recalculado; controles de rolagem reduzidos para um único botão flutuante central que alterna a direção conforme a navegação.
- A faixa de presets mantém os perfis visíveis, mas desativa e dessatura os que não são compatíveis com o projeto/GPU. Os atalhos de qualidade nativos só ficam ativos quando o catálogo daquele projeto oferece opções aplicáveis.
- Cabeçalho do projeto compactado: nome menor, versão e GPU na mesma linha e menos espaço vertical antes dos presets.
- Multi Card Glow Hover ampliado para cartões em regiões aninhadas do editor; slider numérico substituído por trilha horizontal segmentada no padrão Nothing.
- “Ver alterações” abre um modal comparativo com valores padrão e atuais. “Redefinir seção” exige confirmação, grava a restauração nos três editores e gera notificação; o modal também permite restaurar todos os parâmetros.
- Páginas longas mantêm a barra vertical e recebem um comando flutuante discreto de rolagem suave, com seta adaptada à direção do movimento. Sidebar direita reorganizada com controles de console, métricas e ações alinhadas.

- Configurações do jogo grava edições manuais automaticamente nos 13 projetos e seleciona Personalizada no carrossel. O botão Salvar foi removido do editor. O arquivo settings.ini.bak guarda a cópia anterior a cada alteração do INI.

- Nos 13 projetos, os presets disponíveis são aplicados e gravados ao clicar. Na família LARP, os quatro atalhos de qualidade usam backup e gravação atômica, preservam edições pendentes de outras categorias e respeitam a escala do detalhe das texturas.

- Configurações do jogo nos 13 projetos com carrossel de até seis presets visíveis, filtro na aba atual, brilho individual, revisão de alterações e pico de VRAM da última sessão medida.
- Exportação de saves verificada antes da publicação da cópia. Presets de MiniXS, VODKA, JAXE e Sherex AMD incluem as opções avançadas do INI. [Auditoria e limites da transferência](docs/IMPORTACAO-1.3.6.md).
- Corrigidos 14 avisos de compilação.
- KOVAK e SHADDER passam a exportar e importar presets JSON individuais e em pacotes. Cada projeto usa seu próprio catálogo de 112 opções do INI, com validação da versão, da GPU e da seleção Series S ou Series X.

- Importar save verifica os slots SARC do título 7952987A e a integridade dos arquivos antes da confirmação. Preserva o storage local e confere o backup antes da troca. Novas exportações manuais identificam o projeto.
- Importar preset JSON rejeita chaves repetidas, configurações incompletas e opções de outros projetos. As opções personalizadas fora do catálogo LARP permanecem no INI local.

- Monitoramento compacto em Hardware com curva de 30 segundos, métricas em faixa e espaço fixo para a última sessão ou o estado vazio. A captura e o histórico foram preservados.
- Linux experimental, ainda sem teste de uso real. O executável de distribuição passa a se chamar `RunnerAuto-linux-x86_64-Experimental`.
- [PengVIn 0.3.0](docs/PENGVIN.md) no Linux com vínculo local, editor, importação e exportação JSON e saída TOML. Créditos à equipe PengVIn.
- Quatro perfis gráficos experimentais adaptados às opções disponíveis em cada um dos 13 projetos do catálogo.

## [1.3.5] - 2026-12-19

- Distribuição do executável portátil temporariamente suspensa para análise de um alerta de antivírus. O workflow de verificação publica apenas relatórios.
- Traduções em inglês e espanhol do painel de monitoramento alinhadas aos textos da interface.
- Monitoramento com curvas tracejadas, bordas de 0,5 ponto e números ajustados à largura dos cartões.
- Clique no ranking para consultar as cinco melhores sessões por pontuação do mesmo fabricante. Correção do singular nos três idiomas.
- O histórico oferece um ranking separado de referências manuais por FPS médio. Os dados de sessões e o marcador de limpeza da 1.3.4 permanecem inalterados.
- [Verificação local dos arquivos Windows e validação da versão](docs/VALIDACAO-1.3.5.md).

- Na primeira inicialização desta atualização, limpa uma única vez somente o conteúdo de `Monitor/FPS`; não migra sessões antigas e preserva as novas medições nas próximas aberturas.
- Monitoramento opcional no painel Hardware para os 13 projetos no Windows x64. Integra o PresentMon 2.3.1 com ETW, verificação SHA-256, reparo local e teste de acesso.
- FPS médio e máximo, 1% Low, tempo médio entre apresentações e picos amostrados de RAM e VRAM. Controles em português, inglês e espanhol.
- Histórico JSON por fabricante e projeto, versão por sessão, recuperação e comparação de sessões equivalentes.
- [Metodologia e validação em jogo](docs/MONITOR-1.3.4.md).

- Monitor de desempenho e FPS ao vivo ativados por padrão nas novas configurações, preservando escolhas salvas.
- Removida a seção de referências manuais do painel Hardware.
- Histórico de desempenho em cartões responsivos com métricas destacadas, altura automática e navegação por páginas.
- A pasta de monitoramento agora é acessada pelas opções da engrenagem; o switch ativo usa o verde do tema.
- Em Instalados, a opção ABRIR PRESET agora fica no menu PRESET, junto à exportação e importação JSON.

- Verificação dos hashes disponíveis, inclusive após migração de preferências antigas, com bloqueio de divergências.
- Atualizador com validação do diretório e do processo, política de execução do Windows preservada e confirmação antes de fechar o aplicativo.
- Fluxo de build Windows x64 com dupla compilação, auditoria do instalador NSIS, hashes e atestação de origem para tags no GitHub Actions.
- Política de privacidade em três idiomas e documentação das operações sensíveis.

## [1.3.3] - 2026-12-19

- Revisão final dos avisos de compilação em Linux e Windows x64. Os catálogos de configurações passam a integrar a biblioteca Rust do projeto.
- Correções de contexto em português, inglês e espanhol. A Central de notificações atualiza os avisos dos perfis ao trocar o idioma. Importações sem configurações aplicáveis geram uma mensagem informativa.
- A auditoria compara os textos atuais com os catálogos e identifica notificações novas ou alteradas que precisam de revisão.

- Corrigida a primeira seleção de preset do VODKA no topo e no Perfil. Os dois perfis Runner avisam quais projetos oferecem XeSS-FG. JAXE e Clancy usam controles próprios para 2×.
- Instalados permite reparar dependências por projeto com progresso e verificação SHA-256. Atualizado o reconhecimento do SHADDER v11.5.
- Durante a partida, o cabeçalho identifica o projeto ativo e os controles bloqueados explicam o motivo. As pastas do jogo, do projeto e dos presets abrem pelo shell do Windows.
- Novo ícone de Atalhos, textos em três idiomas e links dos 13 projetos nos READMEs. Consulte a [verificação de SDKs e DLLs](docs/SDK-1.3.3.md).

## [1.3.2] - 2026-12-19

- Revisão em português do Brasil, inglês dos EUA e espanhol da Espanha. O atualizador acompanha a troca de idioma e mantém os números de versão, os caminhos e os códigos de erro.
- Traduções de avisos de integridade SHA-256, importação e exportação de presets, mensagens de instalação e inicialização, opções de aparência, atalhos e armazenamento. Os registros técnicos originais são preservados.

- **Runner FPS+** e **Runner Qualidade** aparecem primeiro no seletor ao lado de **Jogar** e no painel **Perfil**. A ordem nova preserva as escolhas salvas.
- A aba **Atalhos do app** passou a se chamar **Atalhos**.
- A Central de notificações informa o nome e a versão disponível de cada projeto assim que a consulta termina. A mesma versão de um projeto aparece uma vez no histórico.
- No Windows, **Baixar e instalar** inicia o download. Após validar o SHA-256, o RunnerAuto pede a confirmação em **Instalar agora** e preserva as configurações antes de fechar.
- O README em português inclui a imagem dos perfis Runner e uma comparação dos ajustes de desempenho e qualidade.

## [1.3.1] - 2026-12-19

### Perfis gráficos

- **Runner FPS+** substitui Sport e passa a ser o perfil inicial de projetos compatíveis em instalações limpas. Usa upscaling em Desempenho e reduz as densidades de pedestres e tráfego para 50% nos motores com esses controles.
- **Runner Qualidade** usa upscaling em Qualidade e densidades de 75% quando disponíveis. O perfil Quality anterior continua disponível.
- Os dois perfis Runner usam Series S, modo janela, limite de 60 FPS, geração de quadros 2x, antisserrilhamento temporal em 0 e desfoque de movimento desligado com limite 8. O gerador é XeSS nos projetos compatíveis ou FSR nos demais com suporte. A resolução de saída é preservada.
- Em AMD, os perfis Runner selecionam FSR e deixam o Reflex desligado. Em NVIDIA RTX compatível, selecionam DLSS e ativam NVIDIA Reflex sem Boost. Os perfis ficam indisponíveis quando o projeto ou a GPU não oferece o upscaler necessário.
- **Normal** passa a se chamar **Equilibrado**. O seletor ao lado de **Jogar** e o painel **Perfil** agora oferecem **Performance**, que seleciona o modo Series S do projeto e restaura os padrões gráficos gerenciados pelo motor.
- Atualizações, reinstalações e restaurações não aplicam Runner FPS+ automaticamente sobre ajustes salvos. O perfil Personalizado continua disponível para recuperar os últimos ajustes manuais.

### Novidades

- O primeiro acesso mostra os atalhos e os quatro passos para jogar. Nas próximas aberturas, aparece apenas a tela de atalhos. Use o botão **?** para revê-la ou altere a exibição em **Preferências › Comportamento**.
- A aba **Atalhos do app** explica os comandos de teclado. **Ctrl+F** abre a busca em **Instalados** a partir de qualquer página e seleciona o texto existente.
- **Ajuda & Diagnóstico** explica como importar e exportar saves e presets JSON.
- **Armazenamento** exibe o espaço usado por atualizações, o volume de instaladores removíveis, a recuperação e o histórico.

### Atualização e recuperação

- No Windows, as configurações migram para `%APPDATA%\RunnerAuto\Config` com conferência da cópia. A origem antiga fica preservada. Cache do atualizador, instaladores, registros e recuperação passam a usar pastas separadas em `%LOCALAPPDATA%\RunnerAuto`.
- **Atualizar agora** preserva as configurações e o registro de instalações. O atualizador deixa de copiar saves, presets, caches e backups anteriores para cada atualização.
- A limpeza exige abertura da versão compatível, configurações válidas, sucesso registrado pelo instalador e SHA-256 correspondente. Instalações com falha ou sem confirmação ficam disponíveis para análise.
- Se as configurações estiverem ausentes ou ilegíveis, o app tenta restaurar uma cópia verificada de atualização pendente. Preserva o arquivo danificado para diagnóstico.
- Mantém a última cópia válida de configuração, dez registros resumidos de operações e até três cópias automáticas distintas por perfil antes de importar presets. A recuperação de uma atualização confirmada pode ser removida após sete dias. Saves, exportações manuais e backups antigos com conteúdo misto ficam fora da limpeza automática.

### Idiomas

- Novas telas, instruções e controles disponíveis em português do Brasil, inglês e espanhol.

## [1.3.0] - 2026-12-19

### Fixed

- Show supported GPU brands on all 13 Home badges, with project details and experimental status below.
- Keep Radeon City and Clancy profile controls in sync with the preset editor and validate imported choices.
- Resolve the edited installation and game path before launch, report the correct project on failure and localize feedback.
- Pass Radeon City bindings and XeSS frame generation settings to the runtime. Harden Clancy dependency checks.

### Radeon City e Clancy

- O catálogo passa a ter 13 projetos. Os novos cartões incluem consulta de versões, instalação, biblioteca local, seleção de GPU e execução direta no Windows x64.
- [Radeon City 0.6.0](https://github.com/Motatech2009/RadeonCity/releases/tag/v0.6.0) usa o motor 0.6.1 do pacote e os shaders do Sherex AMD 2.4.28. O instalador verifica o SHA-256 do pacote complementar antes de extrair os shaders. Os perfis Cidade permitem escolher a meta de 30 FPS ou priorizar texturas próximas.
- [Clancy 1.10.0](https://github.com/ka1qux/clancy-larp/releases/tag/v1.10.0) recebe suporte para AMD, NVIDIA e Intel Arc. O instalador identifica o pacote Windows e ignora o pacote Linux e os arquivos de checksum.
- Os dois projetos oferecem seleção Series S/X, filtros por aba, presets portáteis, gerenciamento de saves e cache, logs e recuperação por versão. Saves existentes do Sherex podem ser transferidos pela biblioteca.

## [1.2.1] - 2026-12-19

### Atualização do RunnerAuto

- A verificação na página Sobre consulta as fontes oficiais mesmo quando o cache local ainda é recente. A consulta respeita os limites de requisições do GitHub.
- A verificação automática deixa de reutilizar respostas antigas que indicavam que o aplicativo já estava atualizado. Enquanto o RunnerAuto está aberto e ocioso, ele volta a verificar a cada 15 minutos até encontrar uma atualização.
- O aviso do próprio RunnerAuto informa a versão e permite abrir o instalador no Windows x64. O rodapé identifica as atualizações dos projetos instalados.
- O registro de instalação passa a incluir data, hora, versão de origem, versão de destino e SHA-256 do instalador.

## [1.2.0] - 2026-12-19

### Larp Zer0 AMD

- O catálogo passa a ter onze projetos. O [Larp Zer0 AMD](https://github.com/Gatewayzero/larp-zer0-amd/releases), de Gatewayzero, tem cartão próprio, links oficiais e filtros para AMD e NVIDIA no Windows x64 com AVX2.
- O instalador valida os componentes do pacote, prepara o perfil antes da primeira partida e reaproveita a pasta do jogo configurada.
- A biblioteca integra Series S/X, presets portáteis, saves, cache, backups e retorno à versão anterior. O script original do projeto permanece intacto.
- As referências de desempenho mostram N/A enquanto não houver uma média de FPS verificada.

### Ajuste do Sport na família Larp

- Sombras direcionais e locais, reflexos, água e iluminação global passam para médio. As texturas descem um nível e os outros sete ajustes de qualidade permanecem em baixo.
- FSR ou DLSS já ativo passa a usar o modo equilibrado. O Sport preserva distância de visão, LOD, resolução, limite de FPS e geração de quadros.
- Se o Sport anterior aparecer como Personalizado, selecione Sport novamente para aplicar o novo ajuste.

## [1.1.0] - 2026-12-18

### VODKA RDNA para AMD Radeon

- O catálogo passa a ter dez projetos. O [VODKA RDNA](https://git.gtahub.st/github/VGLALALA--vodka-rdna/releases), de VGLALALA, ganhou cartão próprio, filtro AMD e acesso às versões oficiais.
- A instalação prepara o Agility SDK 1.620.2, o FidelityFX, o SDL3 e os shaders de substituição. O pacote neural opcional fica separado.
- O editor permite configurar Series S ou X, resolução, FSR, geração de quadros 2x e limite de FPS.
- A biblioteca mantém instalações, presets, saves, cache e backups do RDNA separados do VODKA original.
- Referências do projeto mostra a média publicada de 41,6 FPS em uma RX 7900 XTX a 1080p, sem geração de quadros.

### Correções

- A rotação dos backups de saves mantém a ordem das cópias quando o relógio repete um horário ou recua. Ao iniciar outra sessão sem mudanças no save, o RunnerAuto reutiliza a última cópia verificada.
- O preset gráfico do VODKA RDNA fica disponível no início e no cabeçalho logo após a instalação, antes da primeira execução.
- O VODKA RDNA reconhece a pasta do jogo salva no RunnerAuto e completa o cadastro do executável ao instalar ou reabrir o aplicativo. Uma pasta válida específica do projeto tem prioridade.

### Compatibilidade

- Windows x64, processador com AVX2 e Radeon RDNA2 ou mais recente. O desempenho varia conforme a versão, o hardware e as configurações.

## [1.0.0] - 2026-12-18

### Lançamento inicial

- Catálogo de nove projetos, seleção por GPU e plataforma, instalação e gerenciamento de versões.
- Biblioteca local com pesquisa, seleção coletiva, presets portáveis e perfis gráficos por motor.
- Recuperação de saves por snapshot, escolha de cache ao trocar de versão e backups separados por GPU, projeto e release.
- Verificação de saves antes, durante e após sessões; relatórios de armazenamento e diagnóstico.
- Atualização automática em segundo plano, manifestos estáticos, cache de metadados e alternativa REST com tratamento de limites.
- Validação SHA-256 de instaladores elegíveis e backup antes da atualização.
- Interface em português, inglês e espanhol, temas, notificações e recursos inteligentes de janela e desempenho.
- Windows x64 e build Linux x86_64 experimental; disponibilidade dos motores depende da plataforma e do hardware.
- Documentação consolidada e distribuição sem relatórios internos de desenvolvimento.
