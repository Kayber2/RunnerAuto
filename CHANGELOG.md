# Histórico de alterações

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

- O catálogo passa a ter dez projetos. O [VODKA RDNA](https://github.com/VGLALALA/vodka-rdna/releases), de VGLALALA, ganhou cartão próprio, filtro AMD e acesso às versões oficiais.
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
