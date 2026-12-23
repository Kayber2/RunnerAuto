# RunnerAuto — Recursos e funcionalidades

**Português (Brasil)** · [English (United States)](FEATURES_EN.md) · [Español (España)](FEATURES_ES.md)

**Versão 1.3.7 · Aplicativo desktop open-source · Rust · MIT**

A Home ganhou um carrossel infinito e o catálogo inclui o StivenLVDK, de Stiven Melo. Selecione um projeto com as setas, a roda, o arrasto ou os segmentos. Com o card em foco, Home e End vão aos extremos e Espaço alterna a reprodução automática. Em Preferências, escolha a galeria simples ou ajuste o intervalo. O autoplay começa desligado, com intervalo de 2,8 s.

**[StivenLVDK](https://github.com/Stiven0101/StivenLVDK)** · Windows x64 · NVIDIA RTX / AMD experimental. Use o pacote completo da release. A integração usa os SDKs incluídos e o editor grava apenas opções documentadas em `data/7952987A/settings.ini`.

O RunnerAuto centraliza a descoberta, instalação, atualização, configuração e execução de projetos de jogos. A proposta é simplificar tarefas que normalmente exigiriam downloads manuais, edição de arquivos de configuração e uso de vários launchers independentes.

> O RunnerAuto é um gerenciador de projetos de terceiros. Não inclui os arquivos originais do jogo, não hospeda os projetos e não substitui a necessidade de possuir legalmente o conteúdo utilizado.

## Visão geral

| Área | O que o RunnerAuto oferece |
| --- | --- |
| Catálogo | Quatorze projetos integrados, seleção de releases e filtros de hardware |
| Instalação | Download, extração, validação de integridade e organização de arquivos |
| Biblioteca local | Gerenciamento de instalações, execução, presets, saves e cache |
| Configuração gráfica | Perfis rápidos e editores específicos dos motores |
| Atualizações | Atualização de projetos e do próprio aplicativo; rollback experimental da família Larp |
| Armazenamento | Inventário de espaço, pastas, dados e ferramentas de manutenção |
| Personalização | Temas, imagem de fundo, overlay e opções de movimento |
| Localização | Português brasileiro, inglês americano e espanhol da Espanha |
| Diagnóstico | Notificações, logs, classificação de erros e ajuda integrada |


## Gerenciamento e recuperação

- Recuperação de saves entre releases com seleção por data e hora; escolha independente entre reutilizar o cache anterior e iniciar com cache limpo nos quatorze projetos. As cópias existentes são preservadas; a compatibilidade entre versões depende do jogo.
- Verificação de snapshots antes de jogar, a cada cinco minutos durante a sessão e ao terminar; dados inalterados não geram novas cópias. Resultados em `save-backup.log`.
- Backups separados em `Backup/Save` e `Backup/Preset`, por GPU, projeto e release; migração sem mesclar snapshots conflitantes.
- Armazenamento ordenado por espaço utilizado, com categorias Cache, Game Cache, Data, Project, Logs, Download e Backup.
- Biblioteca local com arte e logotipo dos projetos, pesquisa por nome (Ctrl+F), seleção preservada entre pesquisas, seleção coletiva dos resultados visíveis e ações de presets portáveis na barra de ferramentas; caminho do jogo alinhado ao botão de pasta.
- Restauração do último perfil personalizado pelo cabeçalho ou painel Perfil; refinamento de Sport, Normal e Quality. Sport reduz distância de desenho a 50% e densidade de pedestres e tráfego a 25% onde esses controles existem. Sherex AMD recebe a escala de renderização selecionada.
- Seletor de gerador de quadros na família Larp; opções 2x, 3x e 4x após seleção explícita do gerador. Automático limpa o multiplicador manual; trocar multiplicador preserva o gerador. Motores podem ignorar ou limitar solicitações não suportadas. Registro do gerador e multiplicador solicitados no log de execução.
- Limite experimental de 120 FPS em VODKA, Sherex AMD, KOVAK e SHADDER; Padrão redefine ajustes gráficos gerenciados, incluindo upscaler e gerador. Sherex AMD recebe ajustes de geração de quadros separados do upscaling.
- Verificação de releases estáveis na inicialização e acesso ao atualizador pela notificação; refinamento da detecção RTX, filtragem gráfica e fade do carrossel com ou sem fundo personalizado, usando gradientes curvos até a borda de recorte.


## 1. Primeira execução e configuração

- Assistente de boas-vindas em duas etapas, com detecção automática do idioma de exibição do sistema.
- Busca assistida da pasta do jogo e seleção manual quando necessário.
- Configuração centralizada da pasta raiz do jogo para os projetos que utilizam esse fluxo.
- Diretório padrão de instalação `C:\Games\RunnerAuto`, personalizável nas Preferências.
- Inicialização projetada para evitar a criação antecipada dos diretórios gerenciados antes da conclusão do assistente.
- Preservação das preferências existentes e migração de configurações legadas compatíveis.

## 2. Catálogo de projetos

- Galeria horizontal de projetos com identidade visual individual.
- Consulta às releases publicadas nas fontes configuradas de cada projeto, incluindo catálogos paginados das APIs e fontes alternativas conhecidas.
- Seleção de versões, informações do pacote e identificação de versões principais ou experimentais.
- Verificação de atualizações na abertura e por solicitação do usuário, sem consultas periódicas de releases desnecessárias.
- Detecção de GPU e seleção de sistema operacional para filtrar os pacotes disponíveis.
- Filtros inteligentes de VRAM, RAM, perfis de PC e evidência documental dos requisitos.
- Indicação de instalações existentes e versões disponíveis.
- Acesso às referências, repositórios e páginas alternativas de releases configuradas.

### Projetos integrados

| Projeto | Compatibilidade contemplada pelo código | Integração |
| --- | --- | --- |
| LarpCity | AMD / NVIDIA; variantes por sistema conforme as releases | Instalação, configuração e execução da família Larp |
| LarpCity Neo | AMD / NVIDIA, conforme os pacotes publicados | Integração experimental e independente |
| [Larp Zer0 AMD](https://github.com/Gatewayzero/larp-zer0-amd/releases) | Windows x64 · AVX2 · Radeon RDNA 2–4 / NVIDIA | Gatewayzero · Series S/X · FSR · XeSS · DLSS |
| Larp AMD | AMD Radeon | Instalação, configuração e execução da família Larp |
| MiniXS | Windows x64 · AMD / NVIDIA | Motor direto `MiniXS.exe` |
| VODKA | Windows x64 · NVIDIA; AMD RDNA2+ experimental; caminho Intel Arc previsto no código | Motor direto `vodka.exe`; requer AVX2 |
| [VODKA RDNA](https://git.gtahub.st/github/VGLALALA--vodka-rdna/releases) | Windows x64 · AMD Radeon RDNA2+ · AVX2 | VGLALALA · `vodka-rdna-win64.zip` · FSR · Agility SDK 1.620.2 |
| Sherex AMD | Windows x64 · AMD Radeon | Perfil próprio e script de execução sem launcher |
| JAXE | Windows · AMD Radeon, com referência a RDNA2+ | Motor direto `jaxe.exe` |
| Project-Kovak | Windows x64 · NVIDIA / AMD; Radeon experimental | Motor direto `kovak.exe` |
| [Radeon City](https://github.com/Motatech2009/RadeonCity/releases) | Windows x64 · AMD Radeon | 0.6.0 · Sherex AMD 2.4.28 · FSR / XeSS |
| [Clancy](https://github.com/ka1qux/clancy-larp/releases) | Windows x64 · AMD / NVIDIA / Intel Arc | 1.10.0 · Series S/X · Direct3D 12 |
| [StivenLVDK](https://github.com/Stiven0101/StivenLVDK) | Windows x64 · NVIDIA RTX / AMD experimental | Stiven Melo · v3.9+ · GPL-3.0 |
| [PengVIn](https://radicle.network/nodes/iris.radicle.network/rad%3Az2K8fticzSEZb5PF9YDFk2GHY3V3b) | Linux x86_64 · TOML | Equipe PengVIn · GPL-3.0-or-later |
| SHADDER | Windows x64 · AMD / NVIDIA | Motor direto `shadder-v10-engine.exe` na integração v10.0 |

> A disponibilidade dos pacotes e a compatibilidade real dependem da release, do hardware e dos drivers. O catálogo do VODKA aplica filtros adicionais: AMD a partir de v0.7.0 e Intel Arc a partir de v0.7.6, em releases estáveis. Isso descreve o filtro implementado, não uma certificação de funcionamento em Intel Arc. Linux possui suporte de compilação da aplicação e seleção de plataforma, mas as integrações externas da tabela são direcionadas ao Windows. Consulte as notas dos respectivos projetos. Releases de motores externos incompatíveis podem ser consultadas, mas não instaladas pelo adaptador incompatível. O histórico remoto pode estar incompleto se as fontes estiverem indisponíveis.

## 3. Download, instalação e integridade

- Download de pacotes das fontes de release configuradas, com acompanhamento de progresso.
- Modal de processamento com etapas de download, verificação, extração e finalização.
- Validação automática SHA-256 obrigatória quando existe checksum oficial utilizável.
- Bloqueio de pacotes cujo hash diverge do checksum esperado; aviso e ausência de selo quando não existe hash oficial.
- Registro de integridade da instalação quando a comparação SHA-256 é bem-sucedida.
- Proteções na extração ZIP contra caminhos inválidos, links simbólicos, sobrescrita e expansão excessiva.
- Organização de instalações por fabricante de GPU e projeto, sob `Ports/`.
- Descoberta de instalações reconhecíveis e migração de estruturas legadas, com proteção contra sobrescrita de destinos existentes.
- Preparação de dependências dos motores quando prevista pelo adaptador, incluindo rotinas relacionadas ao Direct3D 12.
- Suporte a diferentes formatos e nomes de pacotes conforme cada projeto.

O selo SHA-256 confirma a comparação do pacote com o hash publicado no momento da instalação; não representa auditoria de segurança do conteúdo nem monitoramento contínuo dos arquivos instalados.

## 4. Biblioteca local e execução

- Visualização dos projetos instalados, versões, caminhos, GPU, plataforma e data de instalação.
- Seleção da instalação ativa e gerenciamento independente dos motores externos.
- Botões de execução e parada, com acompanhamento do processo e recuperação do estado da interface quando uma sessão termina.
- Configuração da pasta do jogo e atalhos para abrir as pastas gerenciadas.
- Execução direta de motores compatíveis sem depender de suas interfaces gráficas externas.
- Acesso aos editores de configurações, presets e recursos específicos de cada projeto.
- Importação e exportação de saves para os projetos com adaptador de gerenciamento de dados.
- Limpeza assistida de caches reconhecidos.
- Desinstalação com verificações de identidade e diretório; opção de preservar saves quando aplicável.
- Acesso local às instalações e configurações existentes mesmo sem conexão; novos downloads e consultas remotas precisam de internet.

## 5. Perfis gráficos e editores de presets

- Na família Larp, Sport usa sombras, reflexos, água e iluminação global em médio, texturas um nível abaixo e escala equilibrada com FSR ou DLSS ativo. Preserva a distância de visão.
- **Smart Performance Profiles** — Padrão limpa janela, upscaling, gerador, multiplicador, limite de FPS e qualidade gerenciada. Resolução e Series S/X permanecem. Ao mudar de perfil, Personalizado guarda o último ajuste manual. Sport, Normal e Quality ajustam detalhes e a escala de um upscaler compatível já ativo.
- Sherex AMD com FSR permite 3x/4x conforme o catálogo. Limite de 120 FPS experimental em Sherex AMD, VODKA, KOVAK e SHADDER.
- O perfil é identificado pelo INI nativo, não por uma preferência global; nenhuma aplicação automática ao jogar. Backups únicos antes de alterar arquivos existentes, gravação temporária sincronizada, proteção contra conflitos e bloqueio durante operações ou edição avançada.
- MiniXS e VODKA exigem inicialização prévia do INI nativo para preservar a lógica legada de execução. Instalações vinculadas e configurações com conflitos ficam bloqueadas; Sherex e KOVAK podem compartilhar caminhos nativos entre versões. A cobertura dos nove adaptadores é estrutural, não certificação de funcionamento de todas as releases. Testes Rust e Windows ainda precisam ser executados.
- Seleção de perfil de console Series S/X nos projetos que oferecem essa opção.
- Controles rápidos de modo janela, upscaling, geração de quadros e limite de FPS, conforme os recursos expostos pelo motor.
- Editor detalhado de configurações da família Larp, com categorias de tela, controles, HUD, memória, upscaling, quadros, qualidade, sombras, texturas e demais opções catalogadas.
- Editores nativos e adaptadores de presets específicos para motores externos.
- Busca de opções nos editores, restauração de valores padrão e gravação de alterações nos formatos suportados.
- Preservação de parâmetros técnicos e identificação das opções indisponíveis.
- Configurações independentes conforme o projeto e o adaptador utilizado.

O RunnerAuto configura parâmetros do motor; não implementa as tecnologias gráficas do jogo. O efeito de FSR, DLSS, Frame Generation, HDR e demais opções depende do projeto, da release e da GPU. Alguns ajustes permanecem exclusivamente no menu nativo do jogo, como os presets avançados do SHADDER (F10).

[Perfis de desempenho inteligentes — technical notes](docs/SMART-PERFORMANCE-PROFILES.md)

## 6. Presets portáveis, saves e backups

- Na desinstalação, a cópia do save aparece quando há arquivos de progresso em `saves` ou `storage`. Apagar cache e remover o SDK são opções independentes, desligadas por padrão. O SDK reutilizável do VODKA fica em `Cache/SDK/<GPU>/VODKA`.
- As cópias de desinstalação ficam em `Backup/Save` e `Cache/Preserved`. Ao reinstalar o mesmo projeto, escolha o save por data e hora e decida separadamente se quer reutilizar a cache ou começar do zero. As cópias permanecem disponíveis. A compatibilidade entre versões depende do jogo. Se trocar de GPU ou driver, prefira a cache limpa. O RunnerAuto mantém a cache do driver e protege dados compartilhados em uso.
- Em Preferências → Comportamento, o backup automático de saves vem ativado com intervalo mínimo de 20 minutos para todos os projetos. Escolha de 5 a 60 minutos em passos de 5 ou 120 minutos. A primeira alteração é verificada após 5 segundos sem gravações. O RunnerAuto também verifica ao iniciar e sair. Desligar a opção interrompe as cópias automáticas e mantém o intervalo escolhido, os backups existentes e a exportação manual.
- Em Armazenamento, o menu SAVES reúne exportação e importação. Backups automáticos mostra o tamanho e a quantidade por projeto e GPU em cada instalação. A limpeza exige confirmação e abrange todas as versões desse grupo. Saves ativos, cópias manuais e backups alterados são preservados. A limpeza aceita os formatos automáticos v1 e v2 com manifesto válido.
- A rotação mantém até três cópias automáticas verificadas por GPU, projeto e versão, incluindo o estado inicial quando disponível. Apenas pastas `auto-v2-*` identificadas pelo manifesto são elegíveis. Cópias antigas, manuais, de importação ou alteradas ficam fora da rotação e podem ocupar espaço adicional.
- Exportação e importação de presets individuais em JSON nos adaptadores compatíveis.
- Seleção de múltiplos projetos na Biblioteca Local para gerar um pacote de presets.
- Validação da identidade do projeto e da release; pacotes múltiplos também consideram a GPU.
- Prévia e confirmação da importação antes de modificar arquivos.
- Backup das configurações existentes antes de importações aplicáveis, com tentativa de recuperação quando uma operação falha.
- Gerenciamento de saves conhecidos dos motores, incluindo perfis que utilizam `data/7952987A/`, `saves` ou `storage`, conforme o adaptador.
- Proteção de saves existentes antes de importações e possibilidade de exportar uma cópia independente.

Os JSONs de presets não incluem executáveis, jogos, saves, credenciais ou caminhos locais. Project-Kovak e SHADDER não possuem troca de presets implementada pelo registro atual; o pacote pode registrar a identidade sem inventar configurações desses motores.

## 7. Atualizações e histórico de versões

### Atualização de projetos

- Consulta de novas releases e seleção de pacotes compatíveis.
- Atualizações completas e incrementais da família Larp com preparação separada da instalação ativa.
- Preservação de versões anteriores para restauração quando o fluxo gera um snapshot válido.

### Rollback (experimental)

O histórico em **VERSÕES** mostra a versão atual e as alternativas locais do mesmo projeto e GPU. Selecione uma versão e confirme para mudar.

- MiniXS, VODKA, Sherex AMD, JAXE, Project-Kovak e SHADDER podem alternar entre pastas gerenciadas com manifesto e executável compatíveis. O processo preserva a pasta anterior e mantém os dados específicos de cada versão. A reinstalação da mesma versão reutiliza sua pasta. Duplicatas antigas não são apagadas automaticamente.
- LarpCity, LarpCity Neo, Larp AMD e Larp Zer0 AMD usam cópias locais com manifesto SHA-256. A restauração valida os arquivos e preserva os dados de usuário reconhecidos.
- Operações bloqueadas durante o jogo ou outra tarefa. Mantenha backups independentes. A troca de versão não garante a compatibilidade entre saves.

### Atualização do próprio RunnerAuto

- Verificação de releases estáveis no repositório oficial ao abrir o aplicativo (em segundo plano) e manualmente pela página Sobre; aviso clicável de nova versão na central de notificações, sem instalação automática.
- Seleção de instaladores Windows x64 elegíveis (EXE/MSI) com digest SHA-256.
- Download HTTPS, validação de tamanho, formato e integridade antes da execução.
- Backup dos dados locais reconhecidos antes de iniciar o instalador oficial interativo.
- Atualização separada da gestão de versões dos projetos, sem desinstalação forçada pelo atualizador.

O instalador continua responsável pela sua própria execução; não há garantia de rollback automático do aplicativo após falha do instalador.

## 8. Hardware, monitoramento e armazenamento

- Detecção de hardware e informações da GPU, com atualização da leitura nas Preferências.
- Filtros por VRAM/RAM e perfis de hardware documentados, sem tratar dados ausentes como prova de incompatibilidade.
- Monitor de desempenho no Windows x64 com FPS ao vivo e histórico local. Ambos os controles vêm ativados nas novas configurações; escolhas salvas são preservadas.
- Em Instalados, o menu PRESET reúne ABRIR PRESET, exportação e importação JSON.
- Em **Hardware**, abra **Armazenamento** para ver o total do projeto selecionado e as categorias em ordem decrescente de tamanho. A leitura inclui as versões locais e os backups disponíveis.
- Página de armazenamento com inventário por categoria, incluindo projetos e SDKs, downloads, dados, caches, logs e backups.
- Expansão dos detalhes por pastas, projetos e GPU quando disponíveis.
- Atalhos para abrir diretórios, atualizar a leitura, gerenciar saves e realizar manutenção de caches e dependências compatíveis.
- Leitura de armazenamento em segundo plano, sob demanda.

**Importante:** as medições dependem de acesso ao ETW e da identificação do processo. Os totais de armazenamento são tamanhos lógicos e podem diferir do espaço físico alocado.

## 9. Interface, personalização e idiomas

- Interface desktop em Rust com egui/eframe e renderizador Glow.
- Navegação superior entre Início, Instalados e Preferências, com acesso à ajuda e notificações.
- Temas escuro e claro, identidade visual esmeralda e galeria de cards.
- Fundo Aurora padrão ou imagem personalizada nos formatos aceitos.
- Overlay configurável por cor hexadecimal, opacidade e ativação.
- Opção para ativar/desativar o efeito Glow Hover dos cards.
- Movimento reduzido e controles de animações.
- Layout adaptável ao tamanho da janela e modais para operações específicas.

### Idiomas ativos

| Idioma | Código |
| --- | --- |
| Português (Brasil) | `pt-BR` |
| English (United States) | `en-US` |
| Español (España) | `es-ES` |

O modo Automático detecta o idioma de exibição do sistema. Idiomas não suportados utilizam inglês americano. Os catálogos são incorporados ao executável e a tradução funciona offline. A seleção manual é persistida; preferências legadas são migradas para os idiomas ativos.

## 10. Preferências e comportamento

- Diretórios de instalação e do jogo configuráveis.
- Seleção de idioma e personalização da aparência.
- Avisos sonoros de conclusão configuráveis.
- **Janelas CMD dos projetos desativadas por padrão**, com ativação manual opcional; os logs continuam disponíveis.
- Minimização ao iniciar o jogo e opção de manter o aplicativo na bandeja do Windows.
- Informações sobre a validação SHA-256.
- Ativação dos filtros inteligentes e efeitos visuais.
- Restauração das configurações padrão.
- Persistência local de preferências, com mecanismos de backup e tratamento de falhas de gravação.

### Modo lateral inteligente (Smart Edge Docking — experimental)

- Switch em **Preferências → Comportamento**, desativado por padrão, com preferências persistentes e restauração de padrões.
- Ancoragem à direita ou esquerda, seleção de monitor, área de ativação, atrasos e durações das animações configuráveis; ocultação e exibição por aproximação do cursor com transições reversíveis.
- Painel compacto, com configurações avançadas recolhíveis. Indicador verde-turquesa ativado por padrão; bloqueio de abertura durante jogos e alfinete manual desativados por padrão. Área de 2 px, abertura de 0 ms, ocultação de 150 ms e animações de 80 ms.
- A janela não reserva espaço da área de trabalho; a ocultação preserva o estado da interface e o processamento dos workers. O monitoramento é interrompido quando o recurso está desativado.
- Implementação Win32 com monitoramento de cursor, proteção para bordas compartilhadas entre monitores e recuperação de posicionamento. Redimensionamentos recalculam a geometria sem ativar o alfinete. Janelas maximizadas ou Snap usam ocultação nativa sem animação de deslocamento, preservando o layout; a troca de monitor pode exigir restaurar a janela. O Linux mantém a janela normal.
- Recurso experimental: compilação e validação interativa no Windows, incluindo DPI misto, bandeja, jogos, recuperação e consumo de recursos, ainda pendentes.

### Smart Game Mode (experimental)

- Proteção contra repinturas excessivas com a janela oculta na bandeja, minimizada ou pelo Modo lateral inteligente, inclusive com Smart Game Mode desligado. As animações de abertura e fechamento do docking não são limitadas.

- Switch em **Preferências → Comportamento → Desempenho**, ativado por padrão em novas configurações e ao restaurar padrões; escolhas salvas são preservadas.
- A minimização ao iniciar um jogo consulta também o estado nativo da janela no Windows, mantendo a economia de CPU após o encerramento do motor. Validação de CPU no Windows ainda pendente.
- Minimização para a bandeja usa a janela minimizada nativa do Windows, em vez de torná-la invisível no egui, com remoção controlada do botão da barra de tarefas e fallback para minimização normal. Correção do problema de CPU documentado no eframe 0.29; validação de execução pendente. Consulte [diagnóstico da bandeja](docs/DIAGNOSTICOS.md).
- Durante uma sessão ativa, reduz efeitos quando a janela está sem foco; após 5 segundos continuamente oculta, libera texturas recriáveis dos cards, fundo e ícones de cabeçalho/Sobre. Também libera cards fora da página Início após 5 segundos de inatividade da galeria e adia sondagens automáticas de rede quando está sem foco durante o jogo. Recarrega ao voltar, mantendo preferências e estado da página.
- Reutiliza o monitoramento de sessões e a política de energia existentes; não encerra CMD/PowerShell, não altera SDKs, saves, presets ou prioridades dos jogos.
- A economia efetiva depende do renderizador e do motor. Consulte [Smart Game Mode](docs/SMART-GAME-MODE.md) para testes e benchmark.

## 11. Notificações, ajuda e diagnóstico

- Central de notificações para eventos, conclusões, avisos e erros.
- Mensagens discretas de estado e alertas de conectividade.
- Ajuda integrada com orientações de configuração, instalação, atualização, cache e perfis.
- Classificação de erros conhecidos de inicialização, execução e dispositivo gráfico.
- Detalhes técnicos com códigos de saída e trechos de logs, quando disponíveis.
- Opção de tentar novamente após falhas de execução reconhecidas.
- Logs de operações e suporte à exportação de diagnóstico.
- Página Sobre com versão, créditos, licenças e aviso legal integral.
- Acesso opcional ao apoio voluntário do projeto via Ko-fi, sem funções exclusivas pagas.

O diagnóstico usa os dados observáveis pelo aplicativo e não promete identificar automaticamente a causa raiz de toda falha de driver ou jogo.

## 12. Arquitetura e manutenção do código-fonte

- `port_manager.rs`: registro comum de fontes e adaptadores dos quatorze projetos, consulta de releases, detecção de instalações e worker compartilhado de instalação; mantém os formatos de registro e a preparação de SDKs/runtimes existentes. A unificação completa do ciclo de atualização e Rollback ainda é incremental.
- Código Rust com integrações modulares, registro central de projetos e adaptadores por motor.
- Operações de download, instalação e outras tarefas pesadas em threads de trabalho nos fluxos implementados.
- Catálogos JSON de localização, carregados por idioma sob demanda, com validação no `build.rs`.
- Scripts de sincronização e auditoria de traduções, instruções para agentes de IA (`AGENTS.md`) e verificações no GitHub Actions.
- Cache limitado de imagens e carregamento sob demanda dos recursos dos cards.
- Frequência de atualização da interface ajustada conforme estado da janela e execução do jogo.
- Compilação Release otimizada, com LTO e remoção de símbolos.
- Scripts para preparação de dependências, compilação Windows/Linux e empacotamento Windows.
- Geração de executável portátil e instaladores Windows NSIS/MSI conforme as ferramentas de build configuradas.
- Testes Rust e documentação técnica de segurança, integridade, persistência e integrações.

Não há uma garantia de consumo máximo de RAM ou CPU. O desempenho precisa ser medido em cada ambiente, e as otimizações não substituem testes funcionais.

## 13. Documentação e contribuição

| Documento | Conteúdo |
| --- | --- |
| [README.md](README.md) | Visão geral e instruções de uso e compilação |
| [Guia de uso](docs/GUIA-DE-USO.md) | Operações e preferências |
| [Projetos e compatibilidade](docs/PORTS-E-COMPATIBILIDADE.md) | Requisitos e integrações |
| [Presets portáveis](docs/PRESETS-PORTAVEIS.md) | Formato e importação/exportação |
| [Pacotes de projetos](docs/PACOTES-PORTS-JSON.md) | Troca de presets de múltiplos projetos |
| [Diagnósticos](docs/DIAGNOSTICOS.md) | Códigos de erro e investigação |
| [Desempenho](docs/DESEMPENHO.md) | Comportamento de recursos e limites |
| [Localização](docs/ARCHITECTURE.md) | Manutenção dos três idiomas |
| [CONTRIBUTING.md](CONTRIBUTING.md) | Contribuições ao código |
| [SECURITY.md](SECURITY.md) | Comunicação de problemas de segurança |
| [Aviso legal](AVISO-LEGAL.md) | Responsabilidades e conteúdo de terceiros |
| [Licenças e créditos](LICENSES/README.md) | Avisos de terceiros |

## Escopo

A disponibilidade depende do motor, da versão, do hardware e da plataforma. Recursos experimentais não constituem garantia de compatibilidade.
