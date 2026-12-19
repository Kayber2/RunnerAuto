# Guia de uso

## 1. Catálogo / Início

Ao abrir o RunnerAuto, o catálogo consulta as versões publicadas pelos projetos integrados. A galeria permite selecionar LarpCity, LarpCity Neo, LARP AMD, Larp Zer0 AMD, MiniXS, VODKA, VODKA RDNA, Sherex AMD, JAXE, Project-Kovak e SHADDER. A lista e os assets são filtrados conforme o sistema operacional, a GPU e os requisitos conhecidos de cada integração.

Selecione o projeto e a versão desejada. Leia as notas e confira o rótulo Principal/Experimental antes de instalar. Pré-releases e builds experimentais podem conter erros e não são recomendadas para todos os usuários.

### Armazenamento do projeto

Em **Hardware**, abra **Armazenamento** para ver o total do projeto selecionado e as categorias em ordem decrescente de tamanho. A leitura inclui as versões locais e os backups disponíveis.

O cabeçalho mostra o total em bytes, KB, MB ou GB. Cada barra representa a fração da categoria no total. **Projeto** reúne os arquivos do motor. **Data** e **Logs** aparecem separados. **Cache** inclui a pasta gerenciada e as cópias preservadas. **Cache do jogo** mostra as pastas de cache e shaders do motor fora dela. **Download**, **Backup > Save** e **Backup > Preset** completam a lista.

A soma considera os arquivos acessíveis nas pastas conhecidas, inclusive em outras unidades. O jogo original e o cache global do driver ficam fora do cálculo. A leitura usa o tamanho lógico dos arquivos. O espaço físico ocupado pode variar.

## 2. Instalar ou atualizar

1. Selecione o projeto e a release compatível.
2. Clique em **Instalar** ou **Atualizar**.
3. Acompanhe o progresso de download, checksum, extração e registro.
4. Se o SHA-256 estiver ativado e houver hash oficial, o RunnerAuto compara o valor antes da extração.
5. Se não houver checksum, um aviso é registrado e a instalação termina sem selo de integridade. Se o valor não corresponder, a instalação é abortada.

Os executáveis e arquivos de jogo não são incluídos no RunnerAuto. Os pacotes vêm dos repositórios oficiais de cada projeto.

### Restaurar uma versão ou recuperar dados

Em **Versões**, abra o histórico, escolha uma versão local e confirme a restauração. O painel mostra o projeto, a versão e as etapas concluídas. Consulte [Histórico de versões](GUIA-DE-USO.md).

Ao reinstalar depois de uma desinstalação, escolha separadamente se deseja recuperar um save e usar o cache preservado. Confira a data da cópia e mantenha a unidade do backup conectada. Começar do zero preserva a cópia arquivada.

## 3. Instalados

A lista única mostra as instalações mais recentes primeiro. Clique na seta de **Detalhes da instalação** para consultar os caminhos, a plataforma e a data.

A tela **Instalados** apresenta os projetos detectados e ações disponíveis. Dependendo do projeto, podem existir:

- **JOGAR:** inicia o projeto integrado, se a implementação de execução estiver disponível.
- **Pasta do Game:** aponta para a pasta do jogo original, geralmente a que contém `game_scarlett_master.exe`.
- **Ativar:** seleciona a instalação usada pelos controles compatíveis.
- **Save / Importar / Exportar:** gerencia os dados de salvamento reconhecidos.
- **Cache / Reparar cache:** oferece limpeza assistida de caches que podem ser reconstruídos pelo jogo ou pelo projeto.
- **Desinstalar:** remove a instalação gerenciada; preserve os saves quando a opção for exibida.

A disponibilidade das ações depende do projeto. Os projetos externos usam adaptadores do RunnerAuto e não abrem GUIs de launchers upstream. Quando um projeto não expõe uma configuração portátil verificável, ela permanece no menu nativo do jogo ou é indicada como indisponível; o aplicativo não cria controles fictícios. Consulte a tabela de compatibilidade.

## 4. Preferências

- **Idioma:** Automático, Português Brasileiro, Inglês ou Espanhol.
- **Aparência:** tema escuro ou claro. Também permite escolher imagens PNG, JPG/JPEG, WebP, BMP, GIF, TIFF/TIF, ICO, TGA, QOI e PNM como fundo do aplicativo, ou restaurar o fundo Aurora padrão. A imagem ocupa toda a janela com `cover`, sem distorção (as bordas podem ser cortadas para ajustar proporções diferentes), e a Aurora é desativada enquanto uma imagem personalizada estiver selecionada. Use o seletor HEX para definir a cor do overlay, ajustar sua opacidade de 0–100% e ativar/desativar a camada. Recomendado: 1920 × 1080 (Full HD), 2560 × 1440 (QHD) ou 3840 × 2160 (4K); para telas ultrawide, prefira uma imagem na proporção do monitor, como 3440 × 1440. São aceitos arquivos de até 24 MB, 8192 px por lado e 24 megapixels. Todas as páginas de Preferências usam a mesma superfície interna da aba Support (`#1A1A1A` no tema escuro); os controles de **Background Overlay** ficam integrados a essa superfície, sem um cartão de fundo adicional.
- **Notificações:** aviso sonoro opcional ao concluir operações.
- **Comportamento:** janelas de console, minimização, movimento reduzido e validação automática SHA-256.
- **Instalação:** diretório raiz para projetos e downloads.
- **Hardware:** permite atualizar a detecção de hardware.
- **Sobre:** versão, autor original e avisos legais.
- **Apoiar:** link voluntário do Ko-fi.

## 5. Configurar o jogo

Quando um projeto exige diretório do jogo, abra suas ações em Instalados e selecione a pasta em que está `game_scarlett_master.exe`. O RunnerAuto grava o caminho esperado pelo projeto; não selecione a pasta `bin` de um projeto por engano.

Na coluna **PERFIL** da Home, as opções de upscaling e Frame Generation (2x, 3x, 4x, 5x, 6x, 8x) são as mesmas em qualquer GPU; quem aceita o valor é o projeto. Veja [DLSS e Frame Generation](DLSS-E-FRAME-GENERATION.md).

## 6. Saves e backups

Antes de remover ou substituir uma instalação, use Exportar Save ou a opção de backup quando disponível. O app reconhece a estrutura `data/7952987A/` nos projetos compatíveis. Mantenha também uma cópia independente dos saves importantes.

## 7. Notificações e diagnósticos

A central de notificações registra conclusões, avisos e erros. A tela Ajuda/Diagnóstico apresenta códigos, detalhes técnicos e exportação de diagnóstico. Antes de compartilhar um log publicamente, revise-o e remova caminhos, nomes de usuário ou informações pessoais.

## Larp Zer0 AMD e Sport

Escolha a versão estável do Larp Zer0 AMD na tela inicial. O projeto recomenda 16 GB de VRAM e cerca de 10 GB livres para cache na primeira execução. Prefira Series S em placas com menos de 16 GB. Os ajustes de memória do motor podem reduzir ainda mais o detalhe das texturas nessas placas.

Depois da instalação, o RunnerAuto usa a pasta global do jogo e prepara o perfil em `data/7952987A/settings.ini`. Selecione Sport novamente se o ajuste anterior aparecer como Personalizado. Para avaliar a mudança, compare com Normal na mesma cena com água e sombras. Mantenha a resolução, o horário e a câmera iguais. Compare o FPS sem geração de quadros, depois de aquecer o cache.

Se aparecer `RA-ZER0-PACKAGE-001`, confira o componente indicado e reinstale o pacote oficial. O código `RA-ZER0-START-001` indica que o script mudou e o adaptador precisa ser revisado. O aplicativo preserva o script original.
