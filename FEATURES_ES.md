# RunnerAuto — Características y funcionalidades

[Português (Brasil)](FEATURES.md) · [English (United States)](FEATURES_EN.md) · **Español (España)**

**Versión 1.3.7 · Aplicación de escritorio de código abierto · Rust · MIT**

Inicio incorpora un carrusel infinito y el catálogo incluye StivenLVDK, de Stiven Melo. Selecciona un proyecto con las flechas, la rueda, el arrastre o los segmentos. Con la tarjeta enfocada, Inicio y Fin saltan a los extremos y Espacio alterna la reproducción automática. En Preferencias, elige la galería simple o cambia el intervalo. La reproducción comienza desactivada, con un intervalo de 2,8 s.

**[StivenLVDK](https://github.com/Stiven0101/StivenLVDK)** · Windows x64 · NVIDIA RTX / AMD experimental. Usa el paquete completo de la versión. La integración usa los SDK incluidos y el editor solo escribe opciones documentadas en `data/7952987A/settings.ini`.

RunnerAuto centraliza el descubrimiento, la instalación, la actualización, la configuración y la ejecución de proyectos de juegos. Su objetivo es simplificar tareas que normalmente requieren descargas manuales, edición de archivos de configuración y el uso de varios lanzadores independientes.

> RunnerAuto gestiona proyectos de terceros. No incluye archivos originales de juegos, no aloja los proyectos ni sustituye la necesidad de disponer legalmente del contenido utilizado.

## Visión general

| Área | Qué ofrece RunnerAuto |
| --- | --- |
| Catálogo | Catorce proyectos integrados, selección de versiones y filtros de hardware |
| Instalación | Descargas, extracción, validación de integridad y organización de archivos |
| Biblioteca local | Gestión de instalaciones, ejecución, perfiles, partidas guardadas y caché |
| Configuración gráfica | Perfiles rápidos y editores específicos de cada motor |
| Actualizaciones | Actualización de proyectos y de la propia aplicación; reversión experimental de la familia Larp |
| Almacenamiento | Inventario de espacio, carpetas, datos y herramientas de mantenimiento |
| Personalización | Temas, imagen de fondo, superposición y opciones de movimiento |
| Localización | Portugués brasileño, inglés estadounidense y español de España |
| Diagnóstico | Notificaciones, registros, clasificación de errores y ayuda integrada |


## Gestión y recuperación

- Recuperación de partidas entre versiones por fecha y hora; elección independiente entre reutilizar la caché anterior o empezar con una caché limpia en los catorce proyectos. Se conservan las copias existentes; la compatibilidad depende del juego.
- Verificación de copias antes de jugar, cada cinco minutos durante la sesión y al finalizar; se omiten datos sin cambios y se registran resultados en `save-backup.log`.
- Copias separadas en `Backup/Save` y `Backup/Preset` por GPU, proyecto y versión; migración sin fusionar copias en conflicto.
- Ordenación por espacio utilizado y categorías Cache, Game Cache, Data, Project, Logs, Download y Backup.
- Biblioteca local con imágenes y logotipos, búsqueda por nombre (Ctrl+F), selección conservada entre búsquedas, selección colectiva de resultados visibles, acciones de presets portátiles en la barra y ruta del juego alineada con el botón de carpeta.
- Restauración del último perfil personalizado desde la cabecera o el panel Perfil; mejoras de Sport, Normal y Quality. Sport reduce la distancia de dibujo al 50% y la densidad de peatones y tráfico al 25% donde existan esos controles. Sherex AMD recibe la escala de renderizado seleccionada.
- Selector de generación de cuadros en Larp; opciones 2x, 3x y 4x tras seleccionar explícitamente el generador. Automático elimina el multiplicador manual; cambiarlo conserva el generador. Los motores pueden ignorar o limitar solicitudes no compatibles. Registro del generador y multiplicador solicitados.
- Límite experimental de 120 FPS en VODKA, Sherex AMD, KOVAK y SHADDER; Predeterminado restablece los ajustes gráficos gestionados, incluido el escalador y el generador. Sherex AMD recibe los ajustes de generación de cuadros separados del escalado.
- Consulta de versiones estables al iniciar y acceso al actualizador desde la notificación; mejoras de detección RTX, filtrado gráfico y degradado del carrusel con o sin fondo personalizado, con gradientes curvos hasta el borde de recorte.


## 1. Primera ejecución y configuración

- Asistente de bienvenida en dos pasos, con detección automática del idioma de visualización del sistema.
- Búsqueda asistida de la carpeta del juego y selección manual cuando sea necesario.
- Configuración centralizada de la carpeta raíz del juego para los proyectos que utilizan este flujo.
- Directorio de instalación predeterminado `C:\Games\RunnerAuto`, personalizable en Preferencias.
- Inicio diseñado para evitar la creación prematura de directorios gestionados antes de completar el asistente.
- Conservación de las preferencias existentes y migración de configuraciones antiguas compatibles.

## 2. Catálogo de proyectos

- Galería horizontal de proyectos con identidad visual individual.
- Consulta de versiones publicadas en las fuentes configuradas de cada proyecto, incluidos catálogos de API paginados y fuentes alternativas conocidas.
- Selección de versiones, información del paquete e identificación de versiones principales o experimentales.
- Comprobación de actualizaciones al iniciar y a petición del usuario, sin consultas periódicas innecesarias.
- Detección de GPU y selección del sistema operativo para filtrar paquetes de instalación disponibles.
- Filtros inteligentes de VRAM, RAM, perfiles de PC y documentación de los requisitos de hardware.
- Indicación de instalaciones existentes y versiones disponibles.
- Acceso a referencias, repositorios y páginas alternativas de versiones configuradas.

### Proyectos integrados

| Proyecto | Compatibilidad contemplada en el código | Integración |
| --- | --- | --- |
| LarpCity | AMD / NVIDIA; variantes por sistema según las versiones | Instalación, configuración y ejecución de la familia Larp |
| LarpCity Neo | AMD / NVIDIA, según los paquetes publicados | Integración experimental e independiente |
| [Larp Zer0 AMD](https://github.com/Gatewayzero/larp-zer0-amd/releases) | Windows x64 · AVX2 · Radeon RDNA 2–4 / NVIDIA | Gatewayzero · Series S/X · FSR · XeSS · DLSS |
| Larp AMD | AMD Radeon | Instalación, configuración y ejecución de la familia Larp |
| MiniXS | Windows x64 · AMD / NVIDIA | Motor directo `MiniXS.exe` |
| VODKA | Windows x64 · NVIDIA; AMD RDNA2+ experimental; vía Intel Arc prevista en el código | Motor directo `vodka.exe`; requiere AVX2 |
| [VODKA RDNA](https://git.gtahub.st/github/VGLALALA--vodka-rdna/releases) | Windows x64 · AMD Radeon RDNA2+ · AVX2 | VGLALALA · `vodka-rdna-win64.zip` · FSR · Agility SDK 1.620.2 |
| Sherex AMD | Windows x64 · AMD Radeon | Perfil propio y script de ejecución sin lanzador |
| JAXE | Windows · AMD Radeon, con referencia a RDNA2+ | Motor directo `jaxe.exe` |
| Project-Kovak | Windows x64 · NVIDIA / AMD; Radeon experimental | Motor directo `kovak.exe` |
| [Radeon City](https://github.com/Motatech2009/RadeonCity/releases) | Windows x64 · AMD Radeon | 0.6.0 · Sherex AMD 2.4.28 · FSR / XeSS |
| [Clancy](https://github.com/ka1qux/clancy-larp/releases) | Windows x64 · AMD / NVIDIA / Intel Arc | 1.10.0 · Series S/X · Direct3D 12 |
| [StivenLVDK](https://github.com/Stiven0101/StivenLVDK) | Windows x64 · NVIDIA RTX / AMD experimental | Stiven Melo · v3.9+ · GPL-3.0 |
| [PengVIn](https://radicle.network/nodes/iris.radicle.network/rad%3Az2K8fticzSEZb5PF9YDFk2GHY3V3b) | Linux x86_64 · TOML | Equipo PengVIn · GPL-3.0-or-later |
| SHADDER | Windows x64 · AMD / NVIDIA | Motor directo `shadder-v10-engine.exe` en la integración v10.0 |

> La disponibilidad de los paquetes y la compatibilidad real dependen de la versión, el hardware y los controladores. El catálogo de VODKA aplica filtros de instalación adicionales: AMD a partir de v0.7.0 e Intel Arc a partir de v0.7.6, en versiones estables. Esto describe el filtro implementado, no una certificación de compatibilidad con Intel Arc. Linux admite la compilación de la aplicación y la selección de plataforma, pero las integraciones externas de la tabla están orientadas a Windows. Consulta las notas de cada proyecto. Las versiones de motores externos no compatibles pueden consultarse, pero no instalarse mediante el adaptador incompatible. El historial remoto puede estar incompleto si las fuentes no están disponibles.

## 3. Descarga, instalación e integridad

- Descarga de paquetes desde las fuentes de versiones configuradas, con seguimiento del progreso.
- Ventana modal de procesamiento con etapas de descarga, comprobación, extracción y finalización.
- Validación automática SHA-256 obligatoria cuando existe una suma de comprobación oficial utilizable.
- Bloqueo de paquetes cuyo hash no coincide con el esperado; aviso y ausencia del distintivo de verificación cuando no existe un hash oficial.
- Registro de integridad de la instalación cuando la comparación SHA-256 es correcta.
- Protecciones en la extracción ZIP frente a rutas no válidas, enlaces simbólicos, sobrescritura y expansión excesiva.
- Organización de instalaciones por fabricante de GPU y proyecto dentro de `Ports/`.
- Detección de instalaciones reconocibles y migración de estructuras antiguas, con protección contra la sobrescritura de destinos existentes.
- Preparación de dependencias de los motores cuando el adaptador lo contempla, incluidas rutinas relacionadas con Direct3D 12.
- Compatibilidad con distintos formatos y nombres de paquetes según el proyecto.

El distintivo SHA-256 confirma la comparación con el hash publicado del paquete en el momento de la instalación; no constituye una auditoría de seguridad del contenido ni una supervisión continua de los archivos instalados.

## 4. Biblioteca local y ejecución

- Visualización de los proyectos instalados, versiones, rutas, GPU, plataforma y fecha de instalación.
- Selección de la instalación activa y gestión independiente de los motores externos.
- Botones de ejecución y parada, seguimiento del proceso y recuperación del estado de la interfaz al finalizar una sesión.
- Configuración de la carpeta del juego y accesos directos a los directorios gestionados.
- Ejecución directa de motores compatibles sin depender de sus interfaces gráficas externas.
- Acceso a editores de configuración, perfiles y funcionalidades específicas de cada proyecto.
- Importación y exportación de partidas guardadas en proyectos con adaptador de gestión de datos.
- Limpieza asistida de cachés reconocidas.
- Desinstalación con comprobaciones de identidad y directorio; opción de conservar las partidas guardadas cuando corresponda.
- Acceso local a instalaciones y configuraciones existentes sin conexión; las descargas nuevas y las consultas remotas requieren internet.

## 5. Perfiles gráficos y editores de presets

- En los proyectos Larp nativos, Sport usa sombras, reflejos, agua e iluminación global en medio, texturas un nivel por debajo y escala equilibrada con FSR o DLSS activo. Conserva la distancia de visión.
- **Smart Performance Profiles** — Predeterminado restablece ventana, reescalado, generador, multiplicador, límite de FPS y calidad gestionada. Conserva resolución y Series S/X. Personalizado guarda el último ajuste manual al cambiar de perfil. Sport, Normal y Quality ajustan detalles y la escala de un reescalador compatible activo.
- Sherex AMD con FSR permite 3x/4x según el catálogo. Límite experimental de 120 FPS en Sherex AMD, VODKA, KOVAK y SHADDER.
- El perfil se identifica a partir del INI nativo, no de una preferencia global; no se aplica automáticamente al iniciar el juego. Copias únicas antes de modificar archivos existentes, escritura temporal sincronizada, comprobación de conflictos y bloqueo durante operaciones o edición avanzada.
- MiniXS y VODKA requieren inicializar previamente el INI nativo para conservar el inicio anterior. Las instalaciones vinculadas y los ajustes en conflicto se bloquean; Sherex y KOVAK pueden compartir rutas nativas entre versiones. La cobertura de los nueve adaptadores es estructural, no certifica todas las versiones. Las pruebas de Rust y Windows siguen pendientes.
- Selección del perfil de consola Series S/X en los proyectos que ofrecen esta opción.
- Controles rápidos de modo ventana, reescalado, generación de fotogramas y límite de FPS, según las funciones del motor.
- Editor detallado de ajustes de la familia Larp, con categorías de pantalla, controles, HUD, memoria, reescalado, fotogramas, calidad, sombras, texturas y otras opciones catalogadas.
- Editores nativos y adaptadores de perfiles específicos para motores externos.
- Búsqueda de opciones, restauración de valores predeterminados y guardado de cambios en los formatos admitidos.
- Conservación de parámetros técnicos e identificación de opciones no disponibles.
- Configuraciones independientes según el proyecto y el adaptador utilizado.

RunnerAuto configura parámetros del motor; no implementa las tecnologías gráficas del juego. El funcionamiento de FSR, DLSS, Frame Generation, HDR y otras opciones depende del proyecto, la versión y la GPU. Algunos ajustes permanecen exclusivamente en el menú nativo del juego, como los perfiles avanzados de SHADDER (F10).

[Perfiles de rendimiento inteligentes — technical notes](docs/SMART-PERFORMANCE-PROFILES.md)

## 6. Presets portátiles, partidas guardadas y copias de seguridad

- Al desinstalar, se ofrece una copia cuando hay archivos de progreso en `saves` o `storage`. Borrar la caché y eliminar el SDK son opciones independientes, desactivadas por defecto. El SDK reutilizable de VODKA se guarda en `Cache/SDK/<GPU>/VODKA`.
- Las copias de desinstalación se guardan en `Backup/Save` y `Cache/Preserved`. Al reinstalar el mismo proyecto, elige la partida por fecha y hora y decide por separado si quieres reutilizar la caché o empezar de cero. Las copias se conservan. La compatibilidad entre versiones depende del juego. Si cambias de GPU o de controlador, es preferible empezar con la caché vacía. RunnerAuto protege la caché del controlador y los datos compartidos en uso.
- En Preferencias → Comportamiento, las copias automáticas de partidas están activadas de forma predeterminada para todos los proyectos con un intervalo mínimo de 20 minutos. Elige de 5 a 60 minutos en pasos de 5 o 120 minutos. El primer cambio se comprueba tras 5 segundos sin escrituras. RunnerAuto también comprueba las partidas al iniciar y salir. Al desactivar la opción se conservan el intervalo, las copias existentes y la exportación manual.
- En Almacenamiento, el menú PARTIDAS reúne la exportación y la importación. Copias automáticas muestra el tamaño y la cantidad por proyecto y GPU en cada instalación. La limpieza requiere confirmación y abarca todas las versiones del grupo. Se conservan las partidas actuales, las copias manuales y las modificadas. Se admiten copias automáticas v1 y v2 con manifiesto válido.
- Se conservan hasta tres copias automáticas verificadas por GPU, proyecto y versión, incluido el estado inicial cuando está disponible. Solo se rotan carpetas `auto-v2-*` identificadas por su manifiesto. Las copias antiguas, manuales, de importación o modificadas se conservan por separado y pueden ocupar espacio adicional.
- Exportación e importación de perfiles individuales en JSON con adaptadores compatibles.
- Selección de varios proyectos en la Biblioteca local para generar un paquete de perfiles.
- Validación de la identidad del proyecto y la versión; los paquetes de varios proyectos también tienen en cuenta la GPU.
- Vista previa y confirmación de la importación antes de modificar archivos.
- Copia de seguridad de la configuración existente antes de las importaciones aplicables, con intento de recuperación si una operación falla.
- Gestión de partidas guardadas reconocidas, incluidos perfiles que utilizan `data/7952987A/`, `saves` o `storage`, según el adaptador.
- Protección de las partidas existentes antes de importar y posibilidad de exportar una copia independiente.

Los JSON de perfiles no incluyen ejecutables, juegos, partidas guardadas, credenciales ni rutas locales. Project-Kovak y SHADDER no tienen intercambio de perfiles implementado en el registro actual; un paquete puede registrar su identidad sin inventar configuraciones de esos motores.

## 7. Actualizaciones e historial de versiones

### Actualización de proyectos

- Consulta de nuevas versiones y selección de paquetes compatibles.
- Actualizaciones completas e incrementales de la familia Larp con preparación separada de la instalación activa.
- Conservación de versiones anteriores para restaurarlas cuando el flujo genera una instantánea válida.

### Reversión de versiones / Rollback (experimental)

El historial en **VERSIONES** muestra la versión actual y las alternativas locales del mismo proyecto y GPU. Selecciona una versión y confirma el cambio.

- MiniXS, VODKA, Sherex AMD, JAXE, Project-Kovak y SHADDER permiten alternar entre carpetas administradas con manifiesto y ejecutable compatibles. Se conservan la carpeta anterior y los datos específicos de cada versión. La reinstalación de la misma versión reutiliza su carpeta. Los duplicados anteriores no se eliminan automáticamente.
- LarpCity, LarpCity Neo, Larp AMD y Larp Zer0 AMD utilizan copias locales con manifiesto SHA-256. La restauración verifica los archivos y conserva los datos de usuario reconocidos.
- Los cambios se bloquean durante el juego u otra operación. Mantén copias independientes. No se garantiza la compatibilidad entre partidas de versiones distintas.

### Actualización de la propia aplicación

- Comprobación de versiones estables en el repositorio oficial al iniciar (en segundo plano) y manualmente desde Acerca de; aviso de nueva versión pulsable en el centro de notificaciones, sin instalación automática.
- Selección de instaladores Windows x64 elegibles (EXE/MSI) con hash SHA-256.
- Descarga HTTPS y validación de tamaño, formato e integridad antes de ejecutar.
- Copia de seguridad de los datos locales reconocidos antes de iniciar el instalador oficial interactivo.
- Actualización separada de la gestión de versiones de proyectos, sin desinstalación forzada por el actualizador.

El instalador sigue siendo responsable de su propia ejecución; no se garantiza la reversión automática de la aplicación si falla el instalador.

## 8. Hardware, monitorización y almacenamiento

- Detección de hardware e información de GPU, con actualización de la lectura en Preferencias.
- Filtros de VRAM/RAM y perfiles de hardware documentados, sin considerar la ausencia de datos una prueba de incompatibilidad.
- Monitor de rendimiento para Windows x64 con FPS en vivo e historial local. Ambos controles están activados en las nuevas configuraciones; se conservan las preferencias guardadas.
- En Instalados, el menú PRESET reúne ABRIR PRESET y la exportación e importación JSON.
- En **Hardware**, abre **Almacenamiento** para ver el total del proyecto seleccionado y las categorías de mayor a menor tamaño. El cálculo incluye las versiones locales y las copias disponibles.
- Página de almacenamiento con inventario por categorías, incluidos proyectos y SDK, descargas, datos, cachés, registros y copias de seguridad.
- Detalles desplegables por carpeta, proyecto y GPU cuando están disponibles.
- Accesos directos para abrir directorios, actualizar el inventario, gestionar partidas guardadas y mantener cachés y dependencias compatibles.
- Lectura de almacenamiento en segundo plano, bajo demanda.

**Importante:** las mediciones dependen del acceso a ETW y de la identificación del proceso. Los totales de almacenamiento son tamaños lógicos y pueden diferir del espacio físico asignado.

## 9. Interfaz, personalización e idiomas

- Interfaz de escritorio en Rust con egui/eframe y renderizador Glow.
- Navegación superior entre Inicio, Instalados y Preferencias, con acceso a ayuda y notificaciones.
- Temas claro y oscuro, identidad visual esmeralda y galería de tarjetas.
- Fondo Aurora predeterminado o imagen personalizada en formatos admitidos.
- Superposición configurable mediante color hexadecimal, opacidad y activación.
- Opción para activar o desactivar el efecto Glow Hover de las tarjetas.
- Movimiento reducido y controles de animaciones.
- Diseño adaptable al tamaño de la ventana y ventanas modales para operaciones específicas.

### Idiomas activos

| Idioma | Código |
| --- | --- |
| Portugués (Brasil) | `pt-BR` |
| Inglés (Estados Unidos) | `en-US` |
| Español (España) | `es-ES` |

El modo Automático detecta el idioma de visualización del sistema. Los idiomas no admitidos utilizan inglés estadounidense. Los catálogos están incorporados al ejecutable y la traducción funciona sin conexión. La selección manual se conserva; las preferencias antiguas se migran a los idiomas activos.

## 10. Preferencias y comportamiento

- Directorios de instalación y del juego configurables.
- Selección del idioma y personalización de la apariencia.
- Avisos sonoros de finalización configurables.
- **Ventanas CMD de los proyectos desactivadas de forma predeterminada**, con activación manual opcional; los registros siguen disponibles.
- Minimización al iniciar el juego y opción de mantener la aplicación en la bandeja del sistema de Windows.
- Información sobre la validación automática SHA-256.
- Activación de filtros inteligentes y efectos visuales.
- Restauración de la configuración predeterminada.
- Persistencia local de preferencias, con mecanismos de copia de seguridad y gestión de fallos de escritura.

### Modo de anclaje lateral inteligente (experimental)

- Interruptor en **Preferencias → Comportamiento**, desactivado de forma predeterminada, con preferencias persistentes y restauración de valores predeterminados.
- Anclaje a la izquierda o a la derecha, selección de monitor, área de activación, retrasos y duraciones de animación configurables; ocultación y apertura por proximidad del cursor con transiciones reversibles.
- Panel compacto con configuración avanzada plegable. Indicador turquesa activado por defecto; bloqueo de apertura durante juegos y fijación manual desactivados por defecto. Área de 2 px, apertura de 0 ms, ocultación de 150 ms y animaciones de 80 ms.
- La ventana no reserva espacio del escritorio; al ocultarla se conservan el estado de la interfaz y el procesamiento de los hilos de trabajo. La supervisión se detiene al desactivar la función.
- Implementación Win32 con supervisión del cursor, protección de bordes compartidos entre monitores y recuperación de posición. El cambio de tamaño recalcula la geometría sin activar la fijación. Las ventanas maximizadas o Snap usan ocultación nativa sin animación de desplazamiento, conservando su diseño; cambiar de monitor puede requerir restaurar la ventana. Linux conserva el comportamiento normal de la ventana.
- Función experimental: compilación y validación interactiva en Windows, incluidos DPI mixtos, bandeja, juegos, recuperación y consumo de recursos, aún pendientes.

### Smart Game Mode (experimental)

- Protección contra redibujados excesivos mientras la ventana está oculta en la bandeja, minimizada u oculta mediante el modo de anclaje lateral inteligente, incluso con Smart Game Mode desactivado. Las animaciones de apertura y cierre no se limitan.

- También libera las texturas de tarjetas de Inicio tras cinco segundos fuera de esa página durante una partida, libera los iconos reconstruibles de cabecera/Acerca de cuando está oculto y aplaza las comprobaciones automáticas de conexión cuando la ventana pierde el foco durante el juego.

- Interruptor en **Preferencias → Comportamiento → Rendimiento**, activado por defecto en nuevas configuraciones y al restaurar valores predeterminados; se conservan las preferencias guardadas.
- La minimización al iniciar un juego también consulta el estado nativo de la ventana en Windows, manteniendo la política de ahorro tras cerrar el motor. La validación de CPU en Windows sigue pendiente.
- La minimización a la bandeja usa la minimización nativa de Windows en lugar de ocultar la ventana de egui, con retirada controlada del botón de la barra de tareas y minimización normal como alternativa. Aborda el problema de CPU documentado en eframe 0.29; la validación en ejecución está pendiente. Véase el [diagnóstico de la bandeja](docs/DIAGNOSTICOS.md).
- Durante una sesión activa, reduce los efectos cuando la ventana pierde el foco; después de 5 segundos de ocultación continua, libera las texturas recuperables de las tarjetas y del fondo. Las recarga al volver, conservando los ajustes y el estado de la página.
- Reutiliza la supervisión de sesiones y la política de energía existentes; no cierra CMD/PowerShell ni modifica SDK, partidas, preajustes o prioridades del juego.
- El ahorro real depende del renderizador y del motor. Consulte [Smart Game Mode](docs/SMART-GAME-MODE.md) para las pruebas y mediciones.

## 11. Notificaciones, ayuda y diagnóstico

- Centro de notificaciones para eventos, finalizaciones, avisos y errores.
- Mensajes discretos de estado y alertas de conectividad.
- Ayuda integrada sobre configuración, instalación, actualización, caché y perfiles.
- Clasificación de errores conocidos de inicio, ejecución y dispositivo gráfico.
- Detalles técnicos con códigos de salida y fragmentos de registros cuando están disponibles.
- Opción de reintentar tras fallos de ejecución reconocidos.
- Registros de operaciones y posibilidad de exportar diagnósticos.
- Página Acerca de con versión, créditos, licencias y aviso legal íntegro.
- Acceso opcional al apoyo voluntario al proyecto mediante Ko-fi, sin funciones exclusivas de pago.

El diagnóstico utiliza los datos observables por la aplicación y no promete identificar automáticamente la causa raíz de todos los fallos de controladores o juegos.

## 12. Arquitectura y mantenimiento del código fuente

- `port_manager.rs`: registro común de fuentes y adaptadores de los catorce proyectos, consulta de versiones, detección de instalaciones e hilo de instalación compartido; conserva los formatos de registro y la preparación de SDK y runtimes existentes. La unificación completa del ciclo de actualización y reversión sigue siendo incremental.
- Código Rust con integraciones modulares, registro central de proyectos y adaptadores de motores.
- Descargas, instalaciones y otras tareas pesadas en hilos de trabajo en los flujos implementados.
- Catálogos JSON de localización cargados por idioma bajo demanda, con validación en `build.rs`.
- Scripts de sincronización y auditoría de traducciones, instrucciones para agentes de IA (`AGENTS.md`) y comprobaciones en GitHub Actions.
- Caché de imágenes limitada y carga bajo demanda de recursos de las tarjetas.
- Frecuencia de actualización de la interfaz ajustada según el estado de la ventana y la ejecución del juego.
- Compilación Release optimizada, con LTO y eliminación de símbolos.
- Scripts de preparación de dependencias, compilación Windows/Linux y empaquetado de Windows.
- Generación de ejecutable portátil e instaladores NSIS/MSI de Windows según las herramientas de compilación configuradas.
- Pruebas Rust y documentación técnica de seguridad, integridad, persistencia e integraciones.

No existe una garantía de consumo máximo de RAM o CPU. El rendimiento debe medirse en cada entorno y las optimizaciones no sustituyen las pruebas funcionales.

## 13. Documentación y contribución

| Documento | Contenido |
| --- | --- |
| [README.md](README.md) | Visión general e instrucciones de uso y compilación |
| [Guía de uso](docs/GUIA-DE-USO.md) | Operaciones y preferencias |
| [Proyectos y compatibilidad](docs/PORTS-E-COMPATIBILIDADE.md) | Requisitos e integraciones |
| [Presets portátiles](docs/PRESETS-PORTAVEIS.md) | Formato e importación/exportación |
| [Paquetes de proyectos](docs/PACOTES-PORTS-JSON.md) | Intercambio de perfiles de varios proyectos |
| [Diagnósticos](docs/DIAGNOSTICOS.md) | Códigos de error e investigación |
| [Rendimiento](docs/DESEMPENHO.md) | Comportamiento de recursos y límites |
| [Localización](docs/ARCHITECTURE.md) | Mantenimiento de los tres idiomas |
| [CONTRIBUTING.md](CONTRIBUTING.md) | Contribuciones al código |
| [SECURITY.md](SECURITY.md) | Comunicación de problemas de seguridad |
| [Aviso legal](AVISO-LEGAL.md) | Responsabilidades y contenido de terceros |
| [Licencias y créditos](LICENSES/README.md) | Avisos de terceros |

## Alcance y estado de la versión

Este inventario combina la revisión estática de 1.0.0 con el changelog 1.0.0; las novedades no se volvieron a validar en el código en esta actualización. La disponibilidad de las acciones depende del proyecto, la versión, el hardware y el estado de la instalación. Las funciones experimentales y sus limitaciones se identifican por separado. La revisión que dio lugar a este documento fue estática; no constituye una certificación de compatibilidad, traducción íntegra, seguridad o funcionamiento en Windows.

---

**RunnerAuto — creado originalmente por Kayber.**  
[Repositorio](https://github.com/Kayber2/RunnerAuto) · [Versiones](https://github.com/Kayber2/RunnerAuto/releases) · [Incidencias](https://github.com/Kayber2/RunnerAuto/issues) · [Licencia MIT](LICENSE)
