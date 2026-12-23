<p align="center"><img src="assets/icons/runnerauto.png" width="120" alt="RunnerAuto"></p>
<h1 align="center">RunnerAuto</h1>
<p align="center">Gestor de código abierto de proyectos y motores de compatibilidad</p>
<p align="center"><img src="https://img.shields.io/github/v/release/Kayber2/RunnerAuto?color=13A984" alt="Latest release"> <img src="https://img.shields.io/badge/Rust-orange" alt="Rust"> <img src="https://img.shields.io/badge/egui%2Feframe-purple" alt="egui/eframe"> <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-green" alt="MIT"></a></p>
<p align="center"><a href="README.md">Português</a> · <a href="README_EN.md">English</a> · <a href="README_ES.md">Español</a></p>
<p align="center"><a href="https://github.com/Kayber2/RunnerAuto/releases"><img src="https://img.shields.io/badge/RunnerAuto-Download-13F9C0?style=for-the-badge&amp;logo=github&amp;logoColor=black" alt="Descargar RunnerAuto"></a></p>
<p align="center">Windows 10/11 x64 · Linux x86_64 (experimental)</p>
<p align="center"><a href="#player">Usuario / Player</a> · <a href="#developer">Desarrollador / Dev</a></p>

**RunnerAuto** es una aplicación de escritorio desarrollada en **Rust**, con interfaz **egui/eframe**. Reúne catálogos de versiones, descargas, instalación, actualizaciones, configuración, gestión de partidas, caché y diagnóstico de proyectos independientes.

> [!NOTE]
> **Crédito original**
>
> RunnerAuto fue creado originalmente por **Kayber**. Consulta la sección de licencia y créditos para obtener información sobre forks.

## RunnerAuto 1.3.9

RunnerAuto 1.3.9 inicia Larp More Better y Victory Bogdy desde la línea de comandos. Configura la carpeta del juego en Instalados y usa el engranaje de Perfil para editar los presets. En Linux, la ejecución mediante GE-Proton es experimental.

Inicio incorpora un carrusel infinito y el catálogo incluye [StivenLVDK](https://github.com/Stiven0101/StivenLVDK), de Stiven Melo.

> [!WARNING]
> **La versión para Linux es experimental y aún no se ha probado en uso real ni en el juego.**

**[PengVIn](https://radicle.network/nodes/iris.radicle.network/rad%3Az2K8fticzSEZb5PF9YDFk2GHY3V3b) 0.3.0** · Equipo de PengVIn · [GPL-3.0-or-later](LICENSES/PengVIn.txt) · [Presets](docs/PENGVIN.md)

En Linux x86_64, descarga `RunnerAuto-1.3.9-Linux-r25-x86_64.run` en la carpeta Descargas. Abre una terminal en esa carpeta (en el gestor de archivos, usa **Abrir en terminal**) y ejecuta:

```bash
bash RunnerAuto-1.3.9-Linux-r25-x86_64.run
```

No uses `sudo` ni `chmod`. El instalador añade RunnerAuto al menú de aplicaciones y, si el sistema tiene una carpeta de escritorio configurada, crea un acceso directo con el icono de la aplicación. Después, inicia RunnerAuto desde el menú o el acceso directo. En Inicio selecciona PengVIn y confirma el destino. El asistente prepara Radicle y vincula el ejecutable tras compilar. Usa Perfil → Editor de preajustes y pulsa Aplicar antes de jugar.

Abre **Benchmarks** junto a **Instalados** para consultar el **Historial de rendimiento** y la **Clasificación**. Selecciona el proyecto en la parte superior. La monitorización sigue en **Hardware**.

El actualizador respeta la política de Windows. La verificación SHA-256 es obligatoria cuando hay un hash disponible. La guía de compilación explica cómo verificar el instalador.

[Privacidad](PRIVACY.md#español) · [Seguridad](SECURITY.md) · [Guía Linux](docs/BUILD-LINUX.md)


En Windows x64, **Monitorizar rendimiento** y **Mostrar FPS en vivo** están activados en las nuevas configuraciones. Se conservan las preferencias guardadas. El engranaje permite reparar PresentMon sin conexión, probar ETW y configurar los FPS en vivo, la RAM, la VRAM, la recuperación y el historial. Al cerrar el juego, consulta la última sesión y el historial por proyecto en `Monitor\FPS`. Hardware muestra solo mediciones locales de rendimiento. [Métricas y diagnóstico en portugués](docs/MONITOR-1.3.4.md).

## RunnerAuto 1.3.3

Cierra el juego y selecciona **Reparar dependencias** en **Instalados** para el proyecto afectado. Los tres accesos a carpetas siguen disponibles durante la partida. [Versiones verificadas y compatibilidad con XeSS-FG (portugués)](docs/SDK-1.3.3.md).

## Sobre el proyecto

RunnerAuto automatiza tareas repetitivas de gestión de proyectos. Consulta las fuentes configuradas de cada proyecto y descarga paquetes bajo demanda. **No incluye ni proporciona archivos originales de juegos.** Utiliza únicamente contenido obtenido legítimamente cuyo uso esté permitido por las licencias y la legislación aplicables.

- Catálogo de proyectos y versiones con filtros de sistema operativo y GPU.
- Instalación y actualización de paquetes desde las fuentes configuradas.
- Gestión de directorios, perfiles y ajustes específicos de cada motor.
- Gestión de partidas, copias de seguridad, caché y herramientas de diagnóstico.
- Interfaz en portugués, inglés y español, temas claro/oscuro y notificaciones.

<a id="player"></a>

## Usuario / Player

### 1. Descargar RunnerAuto

**No necesitas Rust, Cargo ni compilar el código para jugar.** Abre [Releases de RunnerAuto](https://github.com/Kayber2/RunnerAuto/releases) y consulta **Assets** de la última versión estable.

| Archivo / plataforma | Tipo | ¿Cuál elegir? |
| --- | --- | --- |
| `RunnerAuto-setup-x64.exe` | Instalador | **Recomendado** para la mayoría de jugadores. |
| `RunnerAuto-1.3.9-Linux-r25-x86_64.run` | Instalador Linux por usuario | **Recomendado** en Linux x86_64; añade entrada al menú y acceso directo en el escritorio. |
| `RunnerAuto-linux-x86_64-Experimental` | Ejecutable Linux nativo | Alternativa manual/experimental; glibc 2.39 o posterior. |

Descarga solo **una** opción. Los nombres pueden cambiar según la release. La distribución del ejecutable portátil se ha suspendido temporalmente mientras se investiga una alerta antivirus. No descargues **Source code** si solo quieres jugar.

#### Linux x86_64 — cómo ejecutar

Descarga `RunnerAuto-1.3.9-Linux-r25-x86_64.run` desde **Assets**. Abre una terminal en Descargas y ejecuta:

```bash
bash RunnerAuto-1.3.9-Linux-r25-x86_64.run
```

Ejecuta como usuario normal, sin sudo ni chmod. El instalador coloca la aplicación en `~/.local/share/runnerauto-app`, añade una entrada al menú de aplicaciones y crea `RunnerAuto.desktop` en la carpeta de escritorio configurada por el sistema. Conserva los accesos directos creados manualmente. Añade `--verify` para comprobar el contenido antes de instalar o `--uninstall` para retirar los archivos de la aplicación. Se conservan la configuración y las partidas del usuario.

Compatibilidad prevista (sin pruebas de ejecución): Ubuntu 24.04/26.04, Mint 22.x, Debian 13, Fedora reciente, Bazzite, Arch y CachyOS actualizados. Requiere sesión gráfica X11/Wayland y bibliotecas/controladores compatibles. Ubuntu 22.04 y Debian 12 no cumplen la glibc mínima. SteamOS depende de la versión. Consulta la guía Linux. [Guía Linux](docs/BUILD-LINUX.md).

### 2. Instalar y completar el asistente (Wizard)

1. En Windows, ejecuta el instalador. En Linux, ejecuta el archivo `.run` con `bash`, como se muestra arriba.
2. Abre RunnerAuto. El asistente inicial de dos pasos ayuda a configurar la aplicación y detecta el idioma del sistema.
3. Selecciona la **carpeta raíz del juego original**. Utiliza la búsqueda asistida o selecciona manualmente la carpeta que contiene `game_scarlett_master.exe` cuando la integración lo requiera. No selecciones solo el ejecutable.
4. Confirma las opciones y finaliza. El directorio de gestión predeterminado es `C:\Games\RunnerAuto` (Windows) o `~/Games/RunnerAuto` (Linux), modificable en **Preferencias → Instalación**, distinto de la carpeta del juego original.

### 3. Elegir un proyecto y jugar

1. En **Inicio**, comprueba la GPU y el sistema detectados/seleccionados.
2. Elige un proyecto compatible y una release. Lee sus requisitos y notas.
3. Pulsa **Instalar**. RunnerAuto descarga el paquete, comprueba SHA-256 si está disponible y prepara la instalación. Espera a que termine.
4. Selecciona la instalación en **Instalados** o en el catálogo. Revisa la carpeta del juego y los perfiles gráficos si es necesario.
5. Pulsa **JUGAR**. Para finalizar una sesión gestionada, usa **STOP** cuando esté disponible o cierra el juego normalmente.

¡Listo! No necesitas instalar los catorce proyectos.

### Demostraciones de RunnerAuto

Grabaciones reales de la interfaz en portugués, editadas para la demostración.

**Presentación de la aplicación**

Explora el catálogo, la biblioteca local y las preferencias.

<p align="center"><img src="assets/demo.gif" width="100%" alt="Presentación de la aplicación"></p>

<details>
<summary><strong>Importar una partida guardada</strong></summary>

Abre Instalados, elige Guardar → Importar partida, selecciona la carpeta y confirma. Haz una copia de seguridad antes de importar.

<p align="center"><img src="assets/import-save.gif" width="100%" alt="Importar una partida guardada"></p>

</details>

<details>
<summary><strong>Perfiles inteligentes</strong></summary>

Explora los perfiles de rendimiento y los ajustes gráficos disponibles para el motor seleccionado.

<p align="center"><img src="assets/smart-presets.gif" width="100%" alt="Perfiles inteligentes"></p>

</details>


### Requisitos y compatibilidad

- **Windows 10/11 x64** es la plataforma principal; los instaladores indicados son para Windows.
- **Linux**: soporte parcial. LarpCity tiene una ruta específica según la release y dependencias. No se garantiza paridad de proyectos, bandeja o instaladores.
- Internet para catálogos remotos, descargas y actualizaciones. Las instalaciones y opciones locales son accesibles sin conexión según la integración.
- Copia legítima del juego, espacio en disco y GPU/CPU compatibles.

### Funciones

| Función | Qué ofrece al jugador |
| --- | --- |
| Catálogo de catorce proyectos | Filtros por GPU/SO y releases principales o experimentales. |
| Smart Filters | Filtros de VRAM, RAM, perfil del PC y requisitos. |
| Smart Performance Profiles | Predeterminado, Sport, Normal y Quality; Personalizado se deduce de los ajustes gestionados. Conserva resolución, proveedor de escalado, generación de fotogramas, límite de FPS y modo de ventana. |
| Smart Game Mode | Activado por defecto; diseñado para reducir la carga del lanzador durante el juego, sin garantizar mejoras de FPS ni ahorro fijo de RAM. |
| Smart Edge Docking | Acoplamiento lateral experimental en Windows, desactivado por defecto; muestra la ventana desde el borde. |
| Comportamiento de ventana | Minimización al iniciar o cerrar; la bandeja utiliza minimización nativa de Windows, restauración desde la bandeja y alternativa en la barra de tareas. El usuario observó un 0% de CPU en la prueba; no es una garantía universal. |
| Biblioteca local | Instalaciones, actualizaciones, perfiles, partidas, copias, caché y almacenamiento. |
| SHA-256 | Verificación automática si existe un hash válido publicado. |
| Modo sin conexión | Acceso a instalaciones y opciones locales sin bloquear la interfaz. |
| Interfaz | Portugués, inglés y español; temas claro/oscuro, notificaciones y diagnóstico. |
| Rollback (experimental) | El historial permite restaurar copias locales de la familia Larp y activar versiones locales compatibles de los seis proyectos externos. |
| Preajustes portátiles | Importación y exportación JSON individual o en conjunto para adaptadores compatibles. |
| Actualización de RunnerAuto | Consulta de versiones del lanzador y preparación de instaladores Windows compatibles con comprobación de integridad. |
| Monitor de rendimiento | FPS en vivo, resultados de sesiones y memoria muestreada en Windows x64. |

Los modos inteligentes dependen del motor y la plataforma. Los cambios recientes reflejan la documentación y el historial de implementación, no una certificación de rendimiento ni pruebas exhaustivas.



### Gestión y recuperación

- Recuperación de partidas entre versiones por fecha y hora; elección independiente entre reutilizar la caché anterior o empezar con una caché limpia en los catorce proyectos. Se conservan las copias existentes; la compatibilidad depende del juego.
- Verificación de copias antes de jugar, cada cinco minutos durante la sesión y al finalizar; se omiten datos sin cambios y se registran resultados en `save-backup.log`.
- Copias separadas en `Backup/Save` y `Backup/Preset` por GPU, proyecto y versión; migración sin fusionar copias en conflicto.
- Ordenación por espacio utilizado y categorías Cache, Game Cache, Data, Project, Logs, Download y Backup.
- Biblioteca local con imágenes y logotipos, búsqueda por nombre (Ctrl+F), selección conservada entre búsquedas, selección colectiva de resultados visibles, acciones de presets portátiles en la barra y ruta del juego alineada con el botón de carpeta.
- Restauración del último perfil personalizado desde la cabecera o el panel Perfil; mejoras de Sport, Normal y Quality. Sport reduce la distancia de dibujo al 50% y la densidad de peatones y tráfico al 25% donde existan esos controles. Sherex AMD recibe la escala de renderizado seleccionada.
- Selector de generación de cuadros en Larp; opciones 2x, 3x y 4x tras seleccionar explícitamente el generador. Automático elimina el multiplicador manual; cambiarlo conserva el generador. Los motores pueden ignorar o limitar solicitudes no compatibles. Registro del generador y multiplicador solicitados.
- Límite experimental de 120 FPS en VODKA, Sherex AMD, KOVAK y SHADDER; Predeterminado restablece los ajustes gráficos gestionados, incluido el escalador y el generador. Sherex AMD recibe los ajustes de generación de cuadros separados del escalado.
- Consulta de versiones estables al iniciar y acceso al actualizador desde la notificación; mejoras de detección RTX, filtrado gráfico y degradado del carrusel con o sin fondo personalizado, con gradientes curvos hasta el borde de recorte.

### Proyectos disponibles

| Proyecto | Compatibilidad orientativa |
| --- | --- |
| [LarpCity](https://git.larpcity.xyz/larpcity/larp) | AMD / NVIDIA; plataformas según releases. |
| [LarpCity Neo](https://git.larpcity.xyz/larpcity/larpcity-neo) | AMD / NVIDIA según paquete; experimental. |
| [Larp Zer0 AMD](https://github.com/Gatewayzero/larp-zer0-amd/releases) | Windows x64 · AVX2 · Radeon RDNA 2–4 / NVIDIA |
| [Larp AMD](https://git.gtahub.st/github/iceboerg00--larp-amd) | AMD Radeon. |
| [MiniXS](https://git.gtahub.st/github/Androtim--MiniVI) | Windows x64 · AMD / NVIDIA. |
| [VODKA](https://github.com/skuza-oss/vodka) | Windows x64 · NVIDIA RTX y CPU AVX2; otras rutas experimentales/no confirmadas. |
| [VODKA RDNA](https://git.gtahub.st/github/VGLALALA--vodka-rdna/releases) | Windows x64 · AMD Radeon RDNA2+ · AVX2 |
| [Sherex AMD](https://github.com/lyrio4148-code/Sherex-AMD) | Windows x64 · AMD Radeon. |
| [JAXE](https://git.gtahub.st/MrEikka/jaxe) | Windows · AMD Radeon, RDNA2+ según requisitos. |
| [Project-Kovak](https://git.gtahub.st/github/wagnur--Project-Kovak) | Windows x64 · NVIDIA / AMD; Radeon experimental. |
| [Radeon City](https://github.com/Motatech2009/RadeonCity/releases) | Windows x64 · AMD Radeon |
| [Clancy](https://github.com/ka1qux/clancy-larp/releases) | Windows x64 · AMD / NVIDIA / Intel Arc |
| [StivenLVDK](https://github.com/Stiven0101/StivenLVDK) | Windows x64 · NVIDIA RTX / AMD experimental |
| [PengVIn](https://radicle.network/nodes/iris.radicle.network/rad%3Az2K8fticzSEZb5PF9YDFk2GHY3V3b) | Linux x86_64 · TOML |
| [SHADDER](https://github.com/shadder6/SHADDER) | Windows x64 · AMD / NVIDIA según release. |

La disponibilidad, el escalado y las funciones gráficas dependen del motor, GPU y controladores. Consulta [Proyectos y compatibilidad](docs/PORTS-E-COMPATIBILIDADE.md).

### Ayuda rápida

- **Catálogo no disponible:** comprueba la conexión o la fuente; utiliza la biblioteca local sin conexión.
- **Juego no encontrado:** revisa la carpeta raíz del juego.
- **GPU incompatible:** elige un proyecto o release compatible; no fuerces la instalación.
- **SHA-256 distinto:** detén la instalación y comprueba la fuente y el hash publicado antes de volver a intentarlo. Si falta un hash, se muestra un aviso y no se concede sello.
- **Problemas al iniciar:** consulta Ayuda/Diagnóstico y registros o abre una [Issue](https://github.com/Kayber2/RunnerAuto/issues) sin datos personales.

[Guía de uso](docs/GUIA-DE-USO.md) · [Instalación](docs/INSTALACAO-E-PRIMEIROS-PASSOS.md) · [Solución de problemas](docs/SOLUCAO-DE-PROBLEMAS.md)

---

<a id="developer"></a>

## Desarrollador / Dev

### Arquitectura e ingeniería

El núcleo compartido coordina el registro de proyectos, descubrimiento de versiones, detección de instalaciones, comprobación previa del destino y distribución de tareas de instalación. Las descargas, integridad y extracción utilizan servicios comunes. Los adaptadores mantienen los SDK, runtimes, configuración y ejecución específicos. Los catorce proyectos comparten el panel Versiones y la lista de instalaciones.

![Arquitectura de RunnerAuto](assets/SystemArchitectureEngineering-v1.0-es.webp)

![Restauración de una versión local](assets/workflow-v1.0-es.webp)

Las imágenes son representaciones conceptuales de la arquitectura 1.0.0; la reversión de la familia Larp y el acoplamiento lateral en Windows son experimentales.

### Compilar desde el código fuente

Instala Rust estable, Cargo y Visual Studio Build Tools con C++/MSVC en Windows. Clona o descarga el código y ejecuta en la raíz:

```bash
cargo check --locked
cargo test --locked
cargo build --release --locked --bin runnerauto
```

| Script | Finalidad |
| --- | --- |
| `build_windows.bat` | Preparar el ejecutable Release. |
| `build_installers_windows.bat` | Generar instaladores según `packager.json`. |
| `cargo check-SHA-256.bat` | Comprobar compilación, integridad y migración de la preferencia SHA-256. |

Para Linux x86_64, ejecuta `bash build_linux.sh --install-deps` (Ubuntu/Debian) y `bash build_linux.sh`. En Windows 10/11 con WSL2, usa `build_linux.bat --install-deps` y `build_linux.bat` con WSL2 y Rust instalado dentro de Linux. El ejecutable nativo y el instalador `.run` se guardan en `dist/linux/`. Consulta la [guía de compilación Linux](docs/BUILD-LINUX.md). El soporte sigue siendo experimental, sin garantizar paridad con Windows.

### Organización e integridad

- Instalaciones Windows en `C:\Games\RunnerAuto\Ports\AMD` y `C:\Games\RunnerAuto\Ports\NVIDIA` cuando corresponda; los perfiles, partidas, caché y registros dependen del motor.
- SHA-256 obligatorio cuando está disponible: compara el hash publicado antes de extraer. Una discrepancia bloquea la instalación; si falta el hash, se avisa y no se concede sello.
- La comprobación correcta crea `runnerauto-integrity.json`, que acredita la validación inicial, no cambios posteriores. Desactivar la opción omite la comparación.
- Los adaptadores conservan SDK, dependencias y requisitos de ejecución upstream. Los perfiles y capacidades no son necesariamente equivalentes entre motores.
- Smart Game Mode reduce el trabajo en segundo plano y libera recursos gráficos reconstruibles tras cinco segundos de ocultación continua durante una sesión. La corrección de la bandeja evita la ruta de ventana invisible de eframe 0.29.1 mediante minimización nativa. Una prueba del autor mostró un 0% de CPU en la bandeja; no hay benchmark controlado ni garantía universal de RAM o CPU.

### Documentación, pruebas y contribución

[FEATURES — Español](FEATURES_ES.md) · [Português](FEATURES.md) · [English](FEATURES_EN.md) · [Contribuir](CONTRIBUTING.md) · [SHA-256](docs/INTEGRIDADE-SHA256-E-APOIO.md) · [Créditos](LICENSES/PORTS-AUTORES.md)

#### Documentación adicional

**Funciones y rendimiento** — [Perfiles inteligentes](docs/SMART-PERFORMANCE-PROFILES.md) · [Smart Game Mode](docs/SMART-GAME-MODE.md) · [Anclaje lateral inteligente](docs/SMART-GAME-MODE.md) · [Rollback experimental](docs/GUIA-DE-USO.md) · [Preajustes portátiles](docs/PRESETS-PORTAVEIS.md) · [Monitor de rendimiento](docs/MONITOR-1.3.4.md) · [Rendimiento](docs/DESEMPENHO.md) · [Diagnóstico de bandeja](docs/DIAGNOSTICOS.md)

**Desarrollo y publicación** — [Índice de documentación](docs/README.md) · [Arquitectura e integración](docs/ARCHITECTURE.md) · [Idiomas](docs/ARCHITECTURE.md) · [Instrucciones para agentes](AGENTS.md) · [Seguridad](SECURITY.md) · [Historial de versiones](CHANGELOG.md) · [Licencias de terceros](LICENSES/README.md) · [Aviso legal (inglés)](LEGAL.md) · [Releases](https://github.com/Kayber2/RunnerAuto/releases) · [Issues](https://github.com/Kayber2/RunnerAuto/issues)

Crea un fork y una rama, ejecuta las pruebas, describe los cambios y abre un pull request. Actualiza los tres idiomas y la documentación al cambiar cadenas. Conserva instalaciones existentes y prueba filtros GPU, modo sin conexión, descargas, integridad, perfiles, partidas y ciclo de ventanas. No incluyas archivos originales de juegos, secretos ni binarios de terceros sin autorización.

### Código abierto, autor y créditos

- [PengVIn](https://radicle.network/nodes/iris.radicle.network/rad%3Az2K8fticzSEZb5PF9YDFk2GHY3V3b) — **Equipo PengVIn** · [GPL-3.0-or-later](LICENSES/PengVIn.txt)
- [StivenLVDK](https://github.com/Stiven0101/StivenLVDK) — **Stiven Melo** ([Stiven0101](https://github.com/Stiven0101)) · [GPL-3.0](LICENSES/StivenLVDK.txt) · [Releases](https://github.com/Stiven0101/StivenLVDK/releases)

El código propio de RunnerAuto se distribuye bajo la licencia **MIT**. El autor original es **Kayber**.

<a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-13A984" height="80" alt="Licencia MIT"></a>

> [!NOTE]
> **Atribución para forks y modificaciones**
>
> Como reconocimiento voluntario, se recomienda que las versiones modificadas conserven la frase **“RunnerAuto — creado originalmente por Kayber”**, identifiquen a nuevos colaboradores y describan sus cambios. Esta petición no añade condiciones a la licencia MIT. La licencia exige conservar el aviso de copyright y el texto de permiso en copias o partes sustanciales del software. Consulta `LICENSE`.

La licencia MIT de RunnerAuto se aplica al código propio publicado bajo dicha licencia. Los componentes, dependencias, proyectos, juegos, marcas y otros materiales de terceros están sujetos a sus respectivos derechos, licencias y condiciones. La inclusión en el catálogo no implica autorización de redistribución, aprobación ni colaboración. Conserva los avisos de terceros aplicables.

### ☕ Apoya el proyecto

RunnerAuto es un proyecto independiente de código abierto. Las contribuciones voluntarias ayudan a mantener el código y la infraestructura.

<p align="center"><a href="https://ko-fi.com/runnerauto"><img src="https://img.shields.io/badge/Ko--fi-Apoyar%20v%C3%ADa%20Ko--fi-FF5E5B?style=for-the-badge&amp;logo=ko-fi&amp;logoColor=white" height="42" alt="Apoyar vía Ko-fi"></a></p>
<p align="center"><sub>El apoyo no supone la compra de juegos, proyectos, acceso exclusivo ni garantías de soporte, actualizaciones o servicios.</sub></p>

**Aviso legal y límites de responsabilidad:** RunnerAuto es un proyecto independiente, sin afiliación, patrocinio ni respaldo de Rockstar Games o Take-Two Interactive. Los nombres y marcas de terceros pertenecen a sus titulares. El software se proporciona tal cual, conforme a la licencia aplicable, sin garantías adicionales y respetando los derechos legales imperativos. La compatibilidad, disponibilidad y rendimiento varían según los proyectos y el entorno. Consulta las licencias y condiciones aplicables antes de descargar o ejecutar contenido de terceros. La comparación SHA-256 no acredita la ausencia de malware, la autenticidad independiente ni la autorización legal de un paquete. Las comunicaciones fundamentadas sobre derechos de terceros pueden remitirse por el canal de contacto del repositorio, sin publicar datos personales ni material protegido.


[Guía de compilación (inglés)](docs/BUILD-REFERENCE-EN.md)
