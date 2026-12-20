# RunnerAuto · Política de privacidade

Versão 1.3.6 · 19 de dezembro de 2026 · [English](#english) · [Español](#español)

Esta política descreve o aplicativo desktop RunnerAuto mantido por Kayber no [repositório oficial](https://github.com/Kayber2/RunnerAuto). O aplicativo não exige conta. O código revisado não contém envio automático de saves, configurações, histórico de FPS ou logs ao mantenedor.

## Dados processados no computador

- Para listar e executar projetos, o aplicativo lê o sistema operacional, GPU, recursos do processador, memória, espaço em disco, caminhos, versões, processos e identificadores de processo. Caminhos e logs podem revelar o nome de usuário do Windows.
- Preferências, instalações e pastas vinculadas ficam nas configurações. O aplicativo pode criar cópias de saves e presets, snapshots para recuperação, caches de consultas, registros de instalação e diagnósticos de falhas. Exportar ou compartilhar esses arquivos pode revelar caminhos e identificadores pessoais.
- O monitor de desempenho e a exibição de FPS ao vivo vêm ativados nas novas configurações. Você pode desativá-los em Hardware; as escolhas salvas são preservadas. Quando ativado, o PresentMon lê eventos de apresentação do sistema pelo ETW. O fluxo em memória pode incluir outros processos. O RunnerAuto filtra os processos associados ao jogo e guarda resumos com data, duração, projeto, versão, GPU detectada, PID, perfil, FPS, tempos de quadro e, opcionalmente, memória. O monitor não grava vídeo, capturas de tela ou o CSV bruto. A captura funciona sem internet.

## Comunicações externas

O aplicativo verifica conectividade e consulta catálogos e atualizações, inclusive na abertura. Pode acessar GitHub, GitHub Pages, repositórios Forgejo como git.gtahub.st e git.larpcity.xyz, servidores de SDKs como NuGet, espelhos e redes de distribuição. Os servidores recebem o IP da conexão, cabeçalhos HTTP como identificação do aplicativo, horário e recurso solicitado. O recurso pode indicar projeto, versão e plataforma. A seleção de um link de apoio abre o Ko-fi no navegador. Cada serviço tem sua própria política.

Projetos, jogos e instaladores de terceiros executados pelo usuário podem ter comunicações próprias. O RunnerAuto não controla sua retenção de dados. O aplicativo não envia amostras automaticamente ao Avast. O antivírus instalado no computador tem controles próprios.

## Retenção, acesso e exclusão

No Windows, consulte %APPDATA%\RunnerAuto\Config e %LOCALAPPDATA%\RunnerAuto. Instalações antigas podem manter dados na pasta de configuração anterior. A raiz padrão de projetos é C:\Games\RunnerAuto. Em Hardware, a pasta Monitor\FPS contém um JSON por fabricante e projeto. O limite padrão é 100 sessões, ajustável para 30, 500 ou ilimitado. O limite é aplicado na próxima gravação. A recuperação pode gravar um resumo parcial a cada 60 segundos.

Desativar a captura não apaga o histórico. Para excluir medições, feche o aplicativo e remova os JSON desejados e os arquivos .pending correspondentes. Para outros dados, use os controles de armazenamento, backup e remoção. Revise as cópias exportadas e pastas vinculadas separadamente. A desinstalação pode preservar dados locais. Antes de excluir configurações ou saves, guarde uma cópia do que quiser manter.

## Contato

Use as [discussões de suporte no repositório](https://github.com/Kayber2/RunnerAuto/issues) para perguntas gerais. O conteúdo publicado ali é público. Não envie dados pessoais, caminhos privados, credenciais ou saves. Para assuntos sensíveis consulte [SECURITY.md](SECURITY.md). Mudanças desta política serão registradas no histórico deste arquivo.

## English

RunnerAuto 1.3.6 · December 19, 2026. Kayber maintains the [desktop app](https://github.com/Kayber2/RunnerAuto). No account is required. The reviewed client does not automatically upload saves, settings, logs or FPS history to its maintainer.

Locally it reads operating system, CPU capabilities, GPU, memory, disk space, folders, versions and process IDs to manage projects. It stores preferences, installation records, caches, diagnostics, recovery snapshots and optional save and preset backups. Logs and exports may identify your account through paths. Performance monitoring and live FPS are enabled in new settings. You can turn them off in Hardware; saved choices are preserved. PresentMon reads system-wide presentation events through ETW, which may include other processes. RunnerAuto filters the stream and saves local game summaries with time, duration, project, version, detected GPU, PID, profile, FPS, frame times and optional memory readings. It records no video, screenshots or raw CSV. Capture works offline.

Startup and subsequent network checks, release lookups and downloads can contact GitHub, GitHub Pages, Forgejo mirrors including git.gtahub.st and git.larpcity.xyz, NuGet, SDK hosts and CDNs. Servers can receive your IP address, HTTP headers including client identification, request time and requested resource, which may indicate project, version and platform. Support links open Ko-fi in your browser. Third-party games, installers, antivirus software and services have their own policies. RunnerAuto does not automatically submit samples to Avast.

Windows data lives under %APPDATA%\RunnerAuto\Config, %LOCALAPPDATA%\RunnerAuto and your selected root, normally C:\Games\RunnerAuto. Older configuration paths may remain. Hardware opens Monitor\FPS. The limit per vendor and project defaults to 100 sessions, with 30, 500 or unlimited available, applied on write. Recovery may checkpoint every 60 seconds. Turning capture off retains past sessions. Close the app and delete the relevant JSON and .pending files to erase them. Use storage, backup and removal controls for other data. Check exports, linked folders and retained data separately after uninstall. Back up wanted saves first.

Use [public issues](https://github.com/Kayber2/RunnerAuto/issues) for general questions only. Keep personal details, credentials, private paths and saves out of reports. See [SECURITY.md](SECURITY.md) for sensitive reports. Changes are recorded in this file's history.

## Español

RunnerAuto 1.3.6 · 19 de diciembre de 2026. Kayber mantiene la [aplicación de escritorio](https://github.com/Kayber2/RunnerAuto). No requiere cuenta. El cliente revisado no envía automáticamente partidas, ajustes, registros ni historial de FPS al responsable del proyecto.

Para gestionar proyectos, lee localmente el sistema, las capacidades de CPU, GPU, memoria, espacio, rutas, versiones e identificadores de procesos. Guarda preferencias, instalaciones, cachés, diagnósticos, copias de recuperación y copias opcionales de partidas y perfiles. Las rutas pueden revelar el usuario. La monitorización y los FPS en vivo están activados en las nuevas configuraciones. Puedes desactivarlos en Hardware; se conservan las preferencias guardadas. PresentMon lee eventos de presentación del sistema mediante ETW que pueden incluir otros procesos. RunnerAuto filtra los eventos y guarda resúmenes locales del juego con fecha, duración, proyecto, versión, GPU detectada, PID, perfil, FPS, tiempos de cuadro y memoria opcional. No graba vídeo, capturas de pantalla ni el CSV completo. La captura funciona sin conexión.

Las comprobaciones de conexión, catálogos, actualizaciones y descargas, incluso al iniciar, pueden contactar con GitHub, GitHub Pages, Forgejo, git.gtahub.st, git.larpcity.xyz, NuGet, proveedores de SDK y redes de distribución. Los servidores pueden recibir la IP, cabeceras HTTP con identificación del cliente, hora y recurso solicitado, que puede indicar proyecto, versión y plataforma. Los enlaces de apoyo abren Ko-fi en el navegador. Los servicios, juegos, antivirus e instaladores externos tienen sus propias políticas. RunnerAuto no envía muestras automáticamente a Avast.

En Windows, revise %APPDATA%\RunnerAuto\Config, %LOCALAPPDATA%\RunnerAuto y la raíz elegida, normalmente C:\Games\RunnerAuto. Puede haber rutas antiguas. Hardware abre Monitor\FPS. Se conservan 100 sesiones por fabricante y proyecto de forma predeterminada. Hay opciones de 30, 500 o sin límite, aplicadas al guardar. La recuperación puede escribir cada 60 segundos. Desactivar el monitor conserva los datos. Cierre la aplicación y elimine los JSON y archivos .pending correspondientes para borrar las mediciones. Use los controles de almacenamiento, copia y eliminación para otros datos. Revise exportaciones, carpetas vinculadas y datos conservados tras desinstalar. Proteja primero las partidas que desee conservar.

Use las [incidencias públicas](https://github.com/Kayber2/RunnerAuto/issues) solo para dudas generales. No publique datos personales, credenciales, rutas privadas ni partidas. Consulte [SECURITY.md](SECURITY.md) para asuntos sensibles. El historial de este archivo registra los cambios.
