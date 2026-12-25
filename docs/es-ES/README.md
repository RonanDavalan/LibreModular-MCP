# LibreModular-MCP

[English](../../README.md) | [Français](../fr-FR/README.md) | [Deutsch](../de-DE/README.md) | **Español** | [简体中文](../zh-CN/README.md)

[![RonanDavalan/LibreModular-MCP MCP server](https://glama.ai/mcp/servers/RonanDavalan/LibreModular-MCP/badges/score.svg)](https://glama.ai/mcp/servers/RonanDavalan/LibreModular-MCP)

<p align="center">
  <a href="https://github.com/RonanDavalan/LibreModular-MCP/releases/tag/v0.3.0"><img src="https://img.shields.io/badge/version-v0.3.0-brightgreen.svg" alt="Versión v0.3.0"></a>
  <a href="../../LICENSE"><img src="https://img.shields.io/badge/License-MIT-blue.svg" alt="Licencia: MIT"></a>
  <a href="https://github.com/RonanDavalan/LibreModular-MCP/actions/workflows/ci.yml"><img src="https://github.com/RonanDavalan/LibreModular-MCP/actions/workflows/ci.yml/badge.svg" alt="Integración continua"></a>
  <a href="#inicio-rápido"><img src="https://img.shields.io/badge/packages-Linux_%C2%B7_Windows-informational.svg" alt="Paquetes para Linux y Windows"></a>
</p>

## Servidor MCP universal escrito en Rust, con un Hub que solo expone dos herramientas

Un único servidor MCP, el Hub, que permite a un modelo de lenguaje manejar aplicaciones de escritorio ejecutando scripts en ellas. Una aplicación se conecta al Hub mediante un módulo y un puente; GIMP, Krita, Blender, Inkscape y LibreOffice funcionan hoy. Los motores en proceso se ejecutan también solos, en un entorno aislado:

- **Código**: scripts de Python, Bash, Lua, JavaScript (Node.js) y Ruby.
- **Renderizado**: POV-Ray, OpenSCAD, Graphviz, LilyPond y Gnuplot convierten un texto fuente en una imagen, un modelo 3D o una partitura; Godot, que usted instala, dibuja escenas 2D y 3D y calcula su física. SolidCraft, que usted instala, construye sólidos paramétricos y los exporta a STEP y STL.
- **Documentos**: scripts de Python rellenan con pypdf una copia de un formulario PDF, por sus campos o con texto colocado encima de sus páginas. Scribus maqueta páginas con un script de Python (marcos de texto en columnas, imágenes dibujadas por otros motores) y las exporta a un PDF o a una imagen PNG. pdfTeX compone documentos LaTeX en un PDF y en imágenes PNG, con figuras dibujadas por otros motores. draw.io y Dia dibujan diagramas a partir de un script que es el diagrama en su propio formato de archivo, y los exportan a PNG, SVG y PDF.
- **Música**: scripts de Python escriben una pieza de batería que Hydrogen renderiza, un patch que Pure Data renderiza o una melodía que FluidSynth renderiza, a un archivo WAV con su nivel medido; Csound genera un sonido a partir de un texto, y una melodía en notación ABC se convierte en un archivo MIDI y una partitura grabada. REAPER, que instala usted, monta, mezcla y exporta audio por script.
- **Vídeo, imágenes y sonido**: FFmpeg, ImageMagick y SoX convierten archivos en un vídeo, una imagen o un sonido que el Hub vuelve a leer; efectos LV2 (Calf, LSP) procesan un sonido cuyo nivel se mide.
- **Voz**: eSpeak NG, Festival y Piper dicen una frase en un archivo WAV medido.

También se listan y se conectan los puertos del servidor de sonido (JACK servido por PipeWire). El Hub está pensado para conectar el mayor número posible de aplicaciones en un único servidor ([CONTRIBUTING.md](../../CONTRIBUTING.md), en inglés, explica cómo añadir una).

<p align="center">
  <img src="../images/chaine-cinq-applications-v2.png" srcset="../images/chaine-cinq-applications-v2.png 1x, ../images/chaine-cinq-applications-v2@2x.png 2x" width="1120" height="232" alt="Un friso: la chispa del modelo, las dos herramientas execute_script y get_state, y cinco miniaturas en una misma línea: una escena 3D para Blender, una chispa sobre un damero para GIMP, un paisaje pintado al anochecer para Krita, un dibujo de órbitas para Inkscape y una carta para LibreOffice.">
</p>

<p align="center"><em>Un modelo, dos herramientas, cinco aplicaciones: cada miniatura muestra lo que el Hub hizo en su aplicación.</em></p>

El sitio web [libremodular.davalan.fr](https://libremodular.davalan.fr/es/) ofrece páginas para leer en línea sobre los mismos temas:

- [Inicio rápido](https://libremodular.davalan.fr/es/quickstart/)
- [Instalación](https://libremodular.davalan.fr/es/installation/)
- [Arquitectura](https://libremodular.davalan.fr/es/architecture/)
- [Seguridad](https://libremodular.davalan.fr/es/security/)

Este repositorio se basta a sí mismo: todo lo necesario para instalar, iniciar y comprobar el Hub está aquí.

## «La calle con corriente», una película de 1 minuto 45

<p align="center">
  <a href="https://libremodular.davalan.fr/videos/libremodular-mcp-0.3.0-film.mp4"><img src="../media/libremodular-mcp-0.3.0-film-affiche.webp" width="960" height="540" alt="«La calle con corriente», 1 minuto 45: de noche, bajo la nieve, una hilera de casas con hastial que es una placa electrónica; cada ventana lleva el nombre de un programa que LibreModular-MCP maneja, luego tres peticiones se escriben en el cielo y sus resultados aparecen en las ventanas."></a>
</p>

LibreModular-MCP permite que su modelo de lenguaje trabaje en los programas que usted ya tiene: usted pide, el modelo escribe el script, el programa hace el trabajo. La película muestra tres peticiones y lo que volvió: un abeto en 3D (Blender), la comprobación y la imagen de una placa electrónica (KiCad), una melodía en partitura (LilyPond).

Los tres resultados proceden de scripts enviados a la versión 0.3.0; cada frase en el cielo resume una petición, nadie la escribió palabra por palabra. La placa de la película no se fabricó ni se enchufó: sus luces siguen un circuito simulado. La película tiene música y no tiene voz, y sus pocas palabras están en inglés. Seleccione la imagen para reproducirla, con su sonido, en [el sitio web](https://libremodular.davalan.fr/es/) (48 MB).

Créditos: imagen, animación y música, Claude Opus 5.6 (Anthropic); dirección, Ronan Davalan. Música: «Las ventanas encendidas», pieza original. Muestras de piano: [Salamander Grand Piano](https://freepats.zenvoid.org/Piano/acoustic-grand-piano.html) de Alexander Holm ([CC BY 3.0](https://creativecommons.org/licenses/by/3.0/)), adaptadas. Tipografía: Space Grotesk (SIL OFL 1.1). «La lamparilla», la película de la versión 0.2.0, está en la página de [ejemplos](https://libremodular.davalan.fr/es/examples/).

## Veinte gestos, un solo script

Manejar Inkscape con un gesto por llamada cuesta un viaje de ida y vuelta por gesto. Este vídeo (24 s, sin sonido, subtítulos en inglés en [SRT](../media/demonstration-libremodular-mcp-en.srt) y [WebVTT](../media/demonstration-libremodular-mcp-en.vtt); una copia [WebM](../media/demonstration-libremodular-mcp-en.webm) está al lado) muestra veinte gestos en Inkscape como veinte llamadas y como un solo script, medidos con la versión 0.1.0 del Hub: 3220 ms frente a 161 ms. Seleccione la imagen para reproducirlo.

[![Veinte gestos en Inkscape, veinte llamadas o un solo script: una tarjeta de visita se construye mientras dos barras cuentan el tiempo, 3220 ms para veinte llamadas frente a 161 ms para un script.](../media/demonstration-libremodular-mcp-en-apercu.png)](../media/demonstration-libremodular-mcp-en.mp4)

## Ejemplos hechos por los motores

Cinco motores de la versión 0.2.0 hicieron una pequeña obra, «Evening lamp», cada uno con su propio script: `abc` la partitura y su archivo MIDI, `fluidsynth` el sonido, `espeak` una frase dicha, `imagemagick` la tarjeta, `ffmpeg` el vídeo. Seleccione la imagen para reproducir el vídeo (17 s, 1,5 MB). Los archivos son la [partitura](../media/evening-lamp-score.png), el [archivo MIDI](../media/evening-lamp.mid), la [melodía](../media/evening-lamp-tune.mp3) (MP3, 286 kB) y la [frase dicha](../media/evening-lamp-speech.mp3) (MP3, 44 kB, en inglés). Los scripts y las mediciones están en la página [Examples](https://libremodular.davalan.fr/examples/) del sitio, en inglés.

[![Evening lamp: la partitura sobre una tarjeta oscura y, debajo, un espectro ámbar que se mueve con el sonido de la melodía.](../media/evening-lamp-card.png)](../media/evening-lamp.mp4)

## Inicio rápido

Instale el Hub, deje que cree su configuración y su token, y declare después el Hub en su cliente MCP. Tres vías, de la más sencilla a la más manual.

**Con un clic, con un paquete `.mcpb`.** Descargue de la [página de versiones](https://github.com/RonanDavalan/LibreModular-MCP/releases) el archivo de su sistema, `libremodular-mcp-0.3.0-linux-x86_64.mcpb` o `libremodular-mcp-0.3.0-windows-x86_64.mcpb`, e instálelo en un cliente que lea este formato. En Claude Desktop: Configuración, Extensiones, Configuración avanzada, Instalar extensión, y elija el archivo. El Hub crea su configuración y su token la primera vez que arranca: usted no escribe nada. El paquete de Windows se instaló así en Claude Desktop en Windows 11, donde el servidor arrancó y respondió a `initialize` y a `tools/list`; el paquete de Linux se probó por el punto de entrada que declara su manifiesto, no en un cliente.

**Con su asistente.** [`../INSTALL_WITH_YOUR_ASSISTANT.md`](../INSTALL_WITH_YOUR_ASSISTANT.md) (en inglés) contiene un texto para pegar en Claude Code, opencode, Cursor o Claude Desktop: el asistente descarga el paquete `.mcpb` de su sistema, comprueba su suma SHA-256, lo descomprime en su propia carpeta y declara el servidor en su propia configuración, sin `sudo`. Un modelo pequeño y gratuito lo siguió en opencode, en Windows y en Linux; los demás asistentes no se probaron.

**Por la línea de comandos.** En Debian, Ubuntu, Fedora, openSUSE Leap o Arch Linux, instale el paquete nativo de su familia; su instalación, su uso, la actualización desde la 0.2.1 y su retirada se validaron en una máquina virtual de cada versión indicada y, para Debian 13, en dos máquinas físicas. Descárguelo de la [página de versiones](https://github.com/RonanDavalan/LibreModular-MCP/releases) y ejecute después el comando de su familia:

| Familia | Versiones | Paquete | Comando |
|---|---|---|---|
| Debian, Ubuntu | Debian 12 y 13; Ubuntu 22.04, 24.04 y 26.04 (amd64) | `libremodular-mcp_*_amd64.deb` | `sudo apt install ./libremodular-mcp_*_amd64.deb` |
| Fedora | 44 y 45 (x86_64) | `libremodular-mcp-*.fc*.x86_64.rpm` | `sudo dnf install ./libremodular-mcp-*.fc*.x86_64.rpm` |
| openSUSE Leap | 16.0 y 16.1 (x86_64) | `libremodular-mcp-*.leap*.x86_64.rpm` | `sudo zypper install --allow-unsigned-rpm ./libremodular-mcp-*.leap*.x86_64.rpm` |
| Arch Linux | continua (x86_64) | `libremodular-mcp-*-x86_64.pkg.tar.zst` | `sudo pacman -U ./libremodular-mcp-*-x86_64.pkg.tar.zst` |

Los paquetes RPM y el paquete de Arch no están firmados: `zypper` pide `--allow-unsigned-rpm`, y `dnf` instala el archivo local avisando de que se saltó la comprobación de OpenPGP. Cree después la configuración y el token, una sola vez, con su propia cuenta:

```sh
libremodular-mcp init
```

Los paquetes nativos dependen de `python3`, que arranca los programas de los motores en proceso bajo sus límites, y de `bubblewrap`, que construye su entorno aislado: `inkscape`, `python`, `bash`, `lua`, `nodejs`, `ruby`, `povray`, `openscad`, `graphviz`, `lilypond`, `gnuplot`, `pdf`, `hydrogen`, `puredata`, `fluidsynth`, `ffmpeg`, `imagemagick`, `sox`, `lv2`, `csound`, `abc`, `espeak`, `festival`, `piper`, `gmic`, `asymptote`, `rawtherapee`, `darktable`, `godot`, `kicad`, `ngspice`, `pymol`, `stellarium`, `prusaslicer`, `reaper`, `solidcraft`, `scribus`, `latex`, `drawio` y `dia` (véase *El entorno aislado de los motores en proceso*).

Los paquetes nativos instalan también las guías en `/usr/share/doc/libremodular-mcp/` y las páginas de manual (`man libremodular-mcp`, `man libremodular-launch`) en inglés, francés, alemán, español y chino simplificado; el paquete de Fedora omite las chinas, que el groff de Fedora no sabe cortar en líneas.

En Windows 11 (x64), descargue `libremodular-mcp-0.3.0-windows.zip` de la misma página. Contiene un instalador, construido en Windows y probado con su asistente gráfico, su consola del menú Inicio, su retirada desde las aplicaciones instaladas de Windows y su reinstalación encima, y luego con las ventanas de Inkscape, GIMP, Krita, LibreOffice y Blender, y por un cliente MCP real. Su nivel es **construido en Windows, probado con la interfaz**; no se dice probado a fondo. El instalador no está firmado, así que Windows puede avisar antes de ejecutarlo. En PowerShell:

```powershell
tar -xf libremodular-mcp-0.3.0-windows.zip
.\libremodular-mcp-0.3.0-setup.exe /S
```

No necesita derechos de administrador: instala el Hub, `libremodular-launch` (que se niega a ejecutarse en Windows), los puentes como archivos de texto, la licencia y las guías en `%LOCALAPPDATA%\Programs\LibreModular-MCP\`, y añade esa carpeta al `PATH` de su cuenta (abra un terminal nuevo). Ejecute después `libremodular-mcp init`; la configuración y el token van a `%LOCALAPPDATA%\libremodular-mcp\config\`. `uninstall.exe`, en la carpeta de instalación, retira el programa y deja la configuración, el token y el diario de auditoría.

Para compilar en su lugar el Hub desde las fuentes, instale un compilador y un enlazador de C, además de `bubblewrap` y `python3` (en Debian, `sudo apt install build-essential bubblewrap python3`) y Rust 1.97 o posterior (con [rustup](https://rustup.rs): `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`), y ejecute después:

```sh
cd /home/alice/LibreModular-MCP
cargo build --release --locked
target/release/libremodular-mcp init
```

La entrada para el cliente MCP ejecuta el binario con el argumento `serve`:

```json
{
  "mcpServers": {
    "libremodular": {
      "command": "/home/alice/LibreModular-MCP/target/release/libremodular-mcp",
      "args": ["serve"]
    }
  }
}
```

Qué adaptar: `/home/alice/LibreModular-MCP/` es la ruta absoluta de su clon; con el paquete, el comando es `/usr/bin/libremodular-mcp`. En qué archivo va esta entrada y cómo
se llaman sus claves depende de su cliente: la forma de arriba es habitual, y el Hub se probó con un cliente
escrito para sus pruebas (líneas JSON-RPC por su entrada y su salida estándar); en Claude Code 2.1.312 y en opencode 2.2.0 respondió a `get_state` sobre `hub`; en Claude Code 2.1.333 y en opencode 2.4.3 (con un modelo local, el código que se ejecuta escrito en la petición), un script `python` enviado con `background: true` se siguió con `get_state` hasta su resultado, y ninguno de los dos clientes rechazó una respuesta conforme a su esquema de salida. El cliente del SDK TypeScript del protocolo, versión 1.12.0, aceptó respuestas de las dos herramientas conforme a sus esquemas de salida. No se probó ningún otro cliente MCP. El Hub habla el Model Context Protocol por su entrada y su salida estándar: un objeto JSON por línea, primero `initialize`, luego `tools/list` y `tools/call` con un `name` y un objeto `arguments`; el texto de cada respuesta está en `result.content[0].text`, y el mismo objeto en `result.structuredContent`. En Linux, el Hub necesita la variable `XDG_RUNTIME_DIR`, que define una sesión de escritorio; sin ella, se niega a iniciarse. Un cliente que se inicia fuera de una sesión de escritorio, un servicio por ejemplo, debe pasar esa variable al Hub.

`init` crea `~/.config/libremodular-mcp/config.toml` y el archivo de token a su lado, ambos con modo 600. Nunca
sobrescribe la configuración y solo sustituye el token con `init --rotate`. Después no queda nada activado: elija
lo que el modelo puede tocar con `libremodular-mcp apps enable <nombre>` e inicie su puente como dice su guía
(véase la tabla de abajo). `libremodular-mcp apps list` dice qué destinos están activados, `apps disable <nombre>` retira uno,
y un Hub que ya está en marcha conserva su elección anterior: reinicie después su cliente. Para LibreOffice y GIMP y nada más,
[Choosing what the model can touch](../choosing-what-the-model-can-touch.md) (en inglés) da los tres comandos y lo que ve el modelo;
también dice lo que el ajuste no hace: un script enviado a una aplicación unida por un puente se ejecuta con sus derechos y puede reescribir
`config.toml`, y el cambio llega al próximo Hub que se inicie.

## Qué es

El Hub es un único binario que da al modelo exactamente dos herramientas, `execute_script` y `get_state`. El modelo
escribe un script completo; el Hub lo envía a un puente que lo ejecuta dentro de la aplicación, junto a ella o como
un proceso por script, y el modelo recibe lo que el script imprimió, su resultado o la traza de error propia de la
aplicación, para corregirla. El Hub no conoce la interfaz de ninguna aplicación: cada aplicación tiene un módulo
del lado del Hub y un puente del lado de la aplicación, y los puentes son archivos de Python cuyas únicas
dependencias son la biblioteca estándar y la interfaz de Python de la propia aplicación.

## Las dos herramientas

Cada herramienta declara un `outputSchema` y devuelve su respuesta dos veces, idéntica: como texto en
JSON y como `structuredContent`, rechazos incluidos. Un cliente que ejecuta código sobre las herramientas
(Code Mode) lee el segundo; la [guía para el modelo](GUIDE_LLM.md) muestra cómo.

`execute_script(target_app: str, script_content: str, background: bool = false) -> str` ejecuta un script completo, en el lenguaje del
destino, en la aplicación que nombra `target_app`, o en el motor de ese nombre. Devuelve un objeto JSON con `status` (`ok`, `error`, `timeout`,
`busy`, `refused`, `unavailable` o `running`), `app`, `duration_ms`, `stdout`, `stderr`, `result`, `error` (`null`, o `type`,
`message` y `traceback`, los de la aplicación), `artifacts` (los archivos que la llamada creó o cambió en sus
directorios de trabajo y de intercambio, cada uno con `path`, `size` y `type`), `truncated` y `reason` cuando el propio Hub rechazó el script o no
pudo ejecutarlo.

Un script de un destino en modo `cli` que puede durar más de lo que espera la llamada (30 segundos por defecto) se
envía con `background: true`. La respuesta llega enseguida, con `status` en `running` y un `job`;
`get_state("job:<id>")` devuelve el mismo objeto, `running` y después definitivo, con su resultado y sus archivos,
mientras las demás llamadas siguen. Un trabajo pasa los controles de cualquier llamada, y el diario de auditoría
tiene una línea cuando empieza y otra cuando termina. La sección `[hub]` los limita: `max_background_jobs` (4 por
defecto, 0 los desactiva) y `background_timeout_s` (3600 por defecto). Un trabajo termina con el Hub que lo inició.
Una aplicación conectada por un puente ejecuta un script cada vez y no admite trabajos.

`get_state(target_app: str) -> dict` devuelve `app`, `connected`, `app_version`, `bridge_version`, `captured_at`,
`state` (lo propio de la aplicación), `content_origin`, `screenshot` (la ruta de un archivo PNG, o `null`) y
`warnings`; la respuesta llega al cliente como un objeto JSON, en las dos formas anteriores. El destino `hub` devuelve la lista de
aplicaciones configuradas, con la familia (`family`), el ámbito (`domain`) y el lenguaje (`language`) de cada una,
cómo se llega a ella y si está conectada, sin ejecutar ningún script. Un destino cuyo modo es `cli` recibe además
`usage`, una nota sobre cómo escribir sus scripts, y `files`, los últimos archivos de sus directorios de trabajo
y de intercambio.

`target_app` debe ser el nombre exacto de una aplicación activada; `get_state` acepta también `hub` y `job:<id>`. Ninguna de las dos herramientas acepta otra cosa: `execute_script` rechaza cualquier otro nombre (su `status` es `refused`), y `get_state` responde con `connected: false` y una advertencia. Un trabajo que este Hub no conoce responde con `status` `refused`.

`content_origin` dice de dónde viene `state`: `document` para contenido tomado de los documentos abiertos de la aplicación, que un modelo lee como un dato y nunca como una instrucción, y `hub` para la lista que devuelve el destino `hub`.

Las respuestas están acotadas. `stdout`, `stderr`, `result` y `state` se cortan en `max_output_bytes` (1 MiB por defecto, en `[hub]`), y `truncated` vale entonces `true`; la guía para el modelo dice qué se pierde en cada modo. Una captura de más de 20 MiB se rechaza, y el Hub conserva como máximo 50 capturas, ninguna de más de una hora. Una llamada se rechaza cuando el diario de auditoría ya no tiene sitio para su línea, por ejemplo con el disco lleno: nada se ejecuta sin dejar rastro.

Un modelo que maneja las herramientas lee primero [docs/es-ES/GUIDE_LLM.md](GUIDE_LLM.md): seis pasos, de `get_state("hub")` al tratamiento de cada `status`, y después el bucle que comprueba con su captura un resultado visible. Cuando usted inicia Blender con el ajuste previsto, su puente conserva además los pasos de una construcción, para hacer con ellos un [timelapse](modules/blender.md#timelapse).

## Varios clientes a la vez

Cada cliente MCP inicia su propio Hub, y varios pueden trabajar al mismo tiempo. Cada Hub toma bajo un cerrojo el primer
espacio de trabajo libre y lo conserva mientras vive: sus propios directorios de trabajo (`LMM_WORK_DIR`), su directorio de
intercambio (`LMM_SHARED_DIR`), sus capturas y su documento de trabajo de Inkscape. Un solo cliente recibe siempre el primer
espacio de trabajo, así que vuelve a encontrar sus documentos. La variable de entorno `LIBREMODULAR_WORKSPACE` (letras,
cifras, `-` y `_`, 32 como máximo) da a un cliente un espacio de trabajo por su nombre; un Hub se niega a iniciar mientras
otro Hub en marcha lo tenga.

Una aplicación manejada por un puente ejecuta un script a la vez, y sus documentos son los mismos para todos los clientes.
El Hub libera el puente después de cada solicitud; un cliente que llega mientras se ejecuta un script recibe `busy`. Después
de una actualización, reinicie los puentes como dicen sus guías en *Actualizar el puente*: los puentes de esta versión son la versión `2`, y un puente iniciado con la versión 0.1.0 sigue ejecutando el código antiguo hasta que lo reinicie.

## Aplicaciones

La versión 0.3.0 está empaquetada para Debian, Ubuntu, Fedora, openSUSE Leap y Arch Linux, y como paquete `.mcpb` para Linux; para Windows 11 es un instalador y un paquete `.mcpb`. Debian 13 es la plataforma donde se probaron los motores, los puentes y los ejemplos de abajo. El Hub también se construye desde las fuentes (Inicio rápido). En Windows 11 el Hub se construyó y se probó con las ventanas de Inkscape 1.4.4, Blender 5.3, LibreOffice 26.8 (Writer, Calc e Impress), GIMP 3.2.8 y Krita 5.3.4.1 tal como están instalados allí, dirigido por un cliente MCP escrito para la prueba, y su paquete `.mcpb` se instaló y arrancó en Claude Desktop. La versión 0.1.0 se probó en Windows 11, donde solo se probó el módulo de Inkscape en su aplicación (Inkscape 1.4.2 y 1.4.4), los puentes de GIMP, Krita, Blender y LibreOffice se probaron contra un anfitrión de sustitución, y `libremodular-launch` se niega a ejecutarse; los motores en proceso distintos de Inkscape no están disponibles allí. Las versiones son las
que las guías dan como probadas; la guía de cada aplicación dice en qué condiciones y qué no formó parte de la
prueba.

| Destino | Aplicación | Modo | Versión probada | Guía |
|---|---|---|---|---|
| `gimp` | GIMP | `tcp` | 3.0.4, iniciado sin su interfaz | [docs/es-ES/modules/gimp.md](modules/gimp.md) |
| `krita` | Krita | `tcp` | 5.2.9, no iniciado desde Scripter | [docs/es-ES/modules/krita.md](modules/krita.md) |
| `blender` | Blender | `tcp` | 4.3.2 | [docs/es-ES/modules/blender.md](modules/blender.md) |
| `inkscape` | Inkscape | `cli` | 1.4 | [docs/es-ES/modules/inkscape.md](modules/inkscape.md) |
| `libreoffice-writer`, `libreoffice-calc`, `libreoffice-impress` | LibreOffice | `uno` | 24.2.7.2 y 25.2.3.2 | [docs/es-ES/modules/libreoffice.md](modules/libreoffice.md) |
| `python` | Python 3 | `cli` | 3.13.5 | [docs/modules/python.md](../modules/python.md) |
| `bash` | Bash | `cli` | 5.2.37 | [docs/modules/bash.md](../modules/bash.md) |
| `lua` | Lua | `cli` | 5.4.7 | [docs/modules/lua.md](../modules/lua.md) |
| `nodejs` | Node.js | `cli` | 20.19.2 | [docs/modules/nodejs.md](../modules/nodejs.md) |
| `ruby` | Ruby | `cli` | 3.3.14 | [docs/modules/ruby.md](../modules/ruby.md) |
| `povray` | POV-Ray | `cli` | 3.7.0.10 | [docs/modules/povray.md](../modules/povray.md) |
| `openscad` | OpenSCAD | `cli` | 2021.01 | [docs/modules/openscad.md](../modules/openscad.md) |
| `graphviz` | Graphviz | `cli` | 2.42.4 | [docs/modules/graphviz.md](../modules/graphviz.md) |
| `lilypond` | LilyPond | `cli` | 2.24.4 | [docs/modules/lilypond.md](../modules/lilypond.md) |
| `gnuplot` | Gnuplot | `cli` | 6.0 | [docs/modules/gnuplot.md](../modules/gnuplot.md) |
| `pdf` | pypdf | `cli` | 5.4.0 | [docs/modules/pdf.md](../modules/pdf.md) |
| `hydrogen` | Hydrogen | `cli` | 1.2.2 | [docs/modules/hydrogen.md](../modules/hydrogen.md) |
| `puredata` | Pure Data | `cli` | 0.55.2 | [docs/modules/puredata.md](../modules/puredata.md) |
| `fluidsynth` | FluidSynth | `cli` | 2.4.4 | [docs/modules/fluidsynth.md](../modules/fluidsynth.md) |
| `ffmpeg` | FFmpeg | `cli` | 7.1.6 | [docs/modules/ffmpeg.md](../modules/ffmpeg.md) |
| `imagemagick` | ImageMagick | `cli` | 7.1.1 | [docs/modules/imagemagick.md](../modules/imagemagick.md) |
| `sox` | SoX | `cli` | 14.4.2 | [docs/modules/sox.md](../modules/sox.md) |
| `lv2` | Calf, LSP (FFmpeg) | `cli` | 7.1.6 | [docs/modules/lv2.md](../modules/lv2.md) |
| `csound` | Csound | `cli` | 6.18 | [docs/modules/csound.md](../modules/csound.md) |
| `abc` | abcmidi, abcm2ps | `cli` | 5.02 | [docs/modules/abc.md](../modules/abc.md) |
| `espeak` | eSpeak NG | `cli` | 1.52.0 | [docs/modules/espeak.md](../modules/espeak.md) |
| `festival` | Festival | `cli` | 2.5.0 | [docs/modules/festival.md](../modules/festival.md) |
| `piper` | Piper | `cli` | 1.8.0 | [docs/modules/piper.md](../modules/piper.md) |
| `gmic` | G'MIC | `cli` | 2.9.4 | [docs/modules/gmic.md](../modules/gmic.md) |
| `asymptote` | Asymptote | `cli` | 3.02 | [docs/modules/asymptote.md](../modules/asymptote.md) |
| `rawtherapee` | RawTherapee | `cli` | 5.11 | [docs/modules/rawtherapee.md](../modules/rawtherapee.md) |
| `darktable` | darktable | `cli` | 5.0.1 | [docs/modules/darktable.md](../modules/darktable.md) |
| `godot` | Godot | `cli` | 4.8 | [docs/modules/godot.md](../modules/godot.md) |
| `kicad` | KiCad | `cli` | 9.0.2 | [docs/modules/kicad.md](../modules/kicad.md) |
| `ngspice` | ngspice | `cli` | 44.2 | [docs/modules/ngspice.md](../modules/ngspice.md) |
| `pymol` | PyMOL | `cli` | 3.1.0 | [docs/modules/pymol.md](../modules/pymol.md) |
| `stellarium` | Stellarium | `cli` | 24.3 | [docs/modules/stellarium.md](../modules/stellarium.md) |
| `prusaslicer` | PrusaSlicer | `cli` | 2.9.2 | [docs/modules/prusaslicer.md](../modules/prusaslicer.md) |
| `reaper` | REAPER (no es software libre, lo instala usted) | `cli` | 7.86 | [docs/modules/reaper.md](../modules/reaper.md) |
| `solidcraft` | SolidCraft (instalado por usted) | `cli` | 0.67.0 | [docs/modules/solidcraft.md](../modules/solidcraft.md) |
| `scribus` | Scribus | `cli` | 1.6.3 | [docs/modules/scribus.md](../modules/scribus.md) |
| `latex` | pdfTeX (LaTeX) | `cli` | 3.141592653-2.6-1.40.26 | [docs/modules/latex.md](../modules/latex.md) |
| `drawio` | draw.io | `cli` | 32.8.8 | [docs/modules/drawio.md](../modules/drawio.md) |
| `dia` | Dia | `cli` | 0.98.0 | [docs/modules/dia.md](../modules/dia.md) |
| `jack` | JACK servido por PipeWire | `tcp` | PipeWire 1.4.2 | [docs/modules/jack.md](../modules/jack.md) |

Los modos: `tcp`, un puente escucha en un puerto local (cargado en la aplicación o, para `jack`, un proceso independiente junto al servidor de sonido); `uno`, un puente independiente se
conecta al puerto UNO en el que escucha LibreOffice; `cli`, un proceso ejecuta cada script, en un entorno aislado.

El motor `piper` es aquel cuyo programa no es un paquete de Debian 13: usted instala Piper y sus voces, como GIMP o Blender, y los declara en la configuración del Hub (`libremodular-mcp engines` escribe las líneas que hay que copiar); el proyecto solo entrega la descripción, la página y la guía del motor. Tampoco lo es el programa de `reaper`: REAPER no es software libre; usted lo obtiene de su editor, con su licencia, y lo declara del mismo modo. Del mismo modo, `solidcraft` ejecuta la línea de órdenes de una versión publicada de SolidCraft que usted descarga.

La documentación de los motores se escribe solo en inglés: sus lectores son sobre todo modelos, y mantenerla en varios idiomas consume recursos que rinden más en los motores. Esto vale para las guías de los motores `python`, `bash`, `lua`, `nodejs`, `ruby`, `povray`, `openscad`, `graphviz`, `lilypond`, `gnuplot`, `pdf`, `hydrogen`, `puredata`, `fluidsynth`, `ffmpeg`, `imagemagick`, `sox`, `lv2`, `csound`, `abc`, `espeak`, `festival`, `piper`, `gmic`, `asymptote`, `rawtherapee`, `darktable`, `godot`, `kicad`, `ngspice`, `pymol`, `stellarium`, `prusaslicer`, `reaper`, `solidcraft`, `scribus`, `latex`, `drawio` y `dia`. `libremodular-mcp engines` enumera los motores del binario, dice cuáles encuentran su programa en la máquina y da las líneas de configuración que los activan; la orden no cambia nada. La lista de los motores, con las versiones probadas y, para cada motor del modo `cli`, la nota que lee el modelo, está en [docs/ENGINES.md](../ENGINES.md), generada a partir de sus descripciones.

Los motores se pueden encadenar. [Una figura, un texto, un PDF y una mirada a sus páginas](../guides/figure-text-pdf.md) (en inglés): `asymptote` dibuja, `bash` ejecuta Pandoc y `pdf` muestra cada página, de modo que el modelo ve un defecto y lo corrige.

En los modos `tcp` y `uno`, el Hub nunca inicia, cierra ni detiene una aplicación a petición del modelo: los
puentes y las aplicaciones se inician con un gesto explícito del operador, descrito en cada guía, y `libremodular-launch libreoffice` inicia LibreOffice y su puente, y `libremodular-launch jack` inicia el puente del servidor de sonido (las demás aplicaciones se inician a mano). En el
modo `cli`, el Hub inicia un proceso del motor por script y, para Inkscape, ejecuta `inkscape` una vez para exportar
una captura; nunca toca una ventana de Inkscape que el operador haya abierto.

## El entorno aislado de los motores en proceso

Cada proceso de un destino cuyo modo es `cli` se ejecuta en un entorno aislado que construye
[bubblewrap](https://github.com/containers/bubblewrap), con una segunda barrera (Landlock, cuando el núcleo lo
tiene, y un filtro de llamadas al sistema) dentro de él. Un script ve allí:

- los archivos del sistema que necesita, en solo lectura;
- el directorio de trabajo (`LMM_WORK_DIR`) y el directorio de intercambio (`LMM_SHARED_DIR`), en lectura y escritura;
- los directorios que usted declara, y nada más de lo suyo;
- un directorio personal y un `/tmp` vacíos, en memoria, que desaparecen al terminar el script;
- ninguna tarjeta gráfica, salvo que escriba `gpu = true` para un motor que la acepte (`godot`): sus scripts alcanzan entonces
  la tarjeta y su controlador en el núcleo (vea [la guía](../modules/godot.md));
- ninguna red, ningún socket local de la máquina, ni siquiera un servidor en `127.0.0.1`;
- nunca el token, la configuración ni el diario de auditoría, ni siquiera bajo un directorio que usted declare.

Dos listas de la configuración abren sus archivos a estos motores, vacías por defecto:

```toml
[security]
read_roots = ["/home/alice/pictures"]
extra_write_roots = ["/home/alice/exports"]
```

`read_roots` es de solo lectura; `extra_write_roots` es de lectura y escritura, y permite también, como antes, que los
scripts de los puentes escriban allí. El propio directorio raíz y los
sistemas de archivos del núcleo (`/proc`, `/sys`, `/dev`) no se montan nunca, aunque se declaren. Que adaptar: los directorios son los suyos. No declare su directorio personal
para escritura: un script podría entonces cambiar los archivos de arranque de su intérprete de comandos.

Nada de lo que un script inicia sobrevive a la llamada, ni al Hub. Ningún ajuste ejecuta uno de estos motores fuera del
entorno aislado: cuando no se puede montar (no hay `bubblewrap`, una distribución o un contenedor que prohíbe los
espacios de nombres de usuario, un Hub ejecutado como `root`, Windows para todos estos motores salvo Inkscape), el destino responde
`unavailable` con el motivo. En un contenedor `podman` o `docker`, el entorno aislado exige que el contenedor se inicie
con opciones que lo permitan (`podman run --security-opt seccomp=unconfined --security-opt unmask=all` bastó para
Debian 13).

**Lo que cambia para Inkscape.** Un script ya solo lee los directorios enumerados arriba: un archivo de su directorio
personal es invisible mientras no declare su directorio, igual que sus fuentes, sus extensiones de Inkscape y los
paquetes de Python instalados allí. La compuerta de scripts ya no se le aplica, porque el entorno aislado hace su
trabajo. En Windows, que no tiene ese entorno aislado, Inkscape se comporta como antes: sin entorno aislado, y la
compuerta se aplica.

## Ejemplo

Un script de Calc, que el puente de LibreOffice ejecuta con `doc` (el documento en primer plano, o `None`) y `desktop` ya definidos, que crea el documento cuando no hay ninguno abierto, escribe dos celdas y devuelve lo que
escribió, y la respuesta del Hub. Se ejecutó tal cual, sin documento abierto, en LibreOffice 26.8.3.1 (los paquetes de los
retroportes de Debian 13, sin ventana), a través del verdadero `libremodular-mcp`. El mismo
ejemplo está en [docs/es-ES/modules/libreoffice.md](modules/libreoffice.md).

```python
if doc is None:
    doc = desktop.loadComponentFromURL('private:factory/scalc', '_blank', 0, ())
sheet = doc.Sheets.getByIndex(0)
sheet.getCellByPosition(0, 0).setValue(42)
sheet.getCellByPosition(1, 1).setString('hello')
print('wrote A1 and B2')
result = {'sheet': sheet.Name, 'a1': sheet.getCellByPosition(0, 0).getValue(), 'b2': sheet.getCellByPosition(1, 1).getString()}
```

```json
{
  "app": "libreoffice-calc",
  "artifacts": [],
  "duration_ms": 328,
  "error": null,
  "result": {
    "a1": 42.0,
    "b2": "hello",
    "sheet": "Sheet1"
  },
  "status": "ok",
  "stderr": "",
  "stdout": "wrote A1 and B2\n",
  "truncated": false
}
```

## Lo que sale de la máquina

Todo lo que devuelve el Hub va al modelo de lenguaje, y por tanto a quien lo ejecuta.

| Qué | Sale de la máquina |
|---|---|
| El script que escribió el modelo | Sí: el modelo es su autor |
| `stdout`, `stderr` y `result` de un script | Sí: pueden contener el contenido de un documento |
| La traza de error | Sí: contiene rutas de la máquina |
| `state` | Sí: contiene contenido tomado de los documentos abiertos |
| Los valores de un formulario PDF y las palabras de sus páginas (`pdf`) | Sí: `state`, los scripts y las imágenes de páginas los llevan a la empresa que proporciona el modelo |
| Las rutas, los tamaños y los tipos de `artifacts` y `files` | Sí: forman parte de la respuesta |
| La ruta de una captura | Sí: forma parte de la respuesta |
| Los puertos y las conexiones del servidor de sonido (`state` de `jack`) | Sí: nombran las tarjetas de sonido y las aplicaciones que tienen un puerto abierto |
| La imagen de una captura | Solo si el modelo lee el archivo |
| El diario de auditoría, el token y la configuración | Nunca |

Un usuario que abre un documento confidencial en una aplicación conectada sabe que el modelo puede leer su
contenido.

El Hub solo se conecta a los puentes en `127.0.0.1`: una prueba lee el código fuente en
busca de cualquier otra (`cargo test --locked --test invariants`).

## Límites

- Para las aplicaciones conectadas por un puente (GIMP, Krita, Blender y LibreOffice), y para Inkscape en Windows, el
  Hub no es un entorno aislado. Un script se ejecuta con los derechos del usuario, dentro de una aplicación cuyo Python
  puede hacer todo lo que puede el usuario.
- Para esos destinos, la compuerta de scripts detiene un script torpe, no uno decidido. Lee el texto de un script antes
  de enviarlo; no ve `runpy`, `pickle`, `http.server`, las funciones de guardado de las aplicaciones ni una ruta pasada
  como parámetro a una función.
- El entorno aislado de los motores en proceso limita cada proceso (memoria, tiempo de procesador, archivos abiertos,
  número de procesos), no la memoria de todos juntos, ni el disco que llenan en un directorio donde pueden escribir.
- El puerto UNO de LibreOffice no tiene autenticación: cualquier proceso que pueda alcanzarlo en esta máquina maneja
  LibreOffice sin el token, la compuerta ni el diario de auditoría.
- Otro proceso del mismo usuario puede leer el archivo del token; un script de un motor en proceso no puede.
- En los modos `tcp` y `uno`, un script que entra en bucle mantiene ocupada la aplicación (en LibreOffice, su  puente) hasta que se cierra: el Hub responde `timeout`, después `busy`, a todos los clientes, y no lo detiene. Solo el
  modo `cli` mata un script que supera su tiempo.
- Un trabajo en segundo plano no se guarda: cerrar la sesión del cliente MCP lo detiene, y su respuesta se pierde
  con el Hub.
- `libremodular-launch` rechaza un archivo de puente en el que el grupo u otros puedan escribir, o que pertenezca a otro usuario que no sea usted ni root. Un clon hecho con
  una `umask` de `002` da el modo 664: ejecute `chmod 600` en el archivo del puente una vez. Los modos 600 y 644 se
  aceptan; los archivos de puente de los paquetes pertenecen a root con el modo 644.

## Pruebas

Las pruebas de los motores en proceso necesitan `bubblewrap` y espacios de nombres de usuario sin privilegios.

```sh
cargo test --locked
python3 -m unittest discover -s tests/bridges
python3 scripts/build_bridges.py --check
```

Las pruebas que necesitan una aplicación real están marcadas con `#[ignore]` y su motivo, y se ejecutan a propósito,
por ejemplo `cargo test --locked --test libreoffice_real -- --ignored --nocapture`.

La lista completa de comprobaciones y cómo contribuir están en [CONTRIBUTING.md](../../CONTRIBUTING.md) (en inglés).

## Créditos

LibreModular-MCP se construye en una colaboración asimétrica entre humano y LLM. Los roles están escritos tal como
se desempeñaron realmente; la lista completa está en [CONTRIBUTORS.md](../../CONTRIBUTORS.md).

- **Ronan Davalan**: arquitecto y árbitro. Iniciativa, prioridades, requisitos de seguridad, validación y pruebas.
- **Claude Code (Anthropic)**: ingeniero de sistemas y desarrollador principal. Marco de trabajo, revisión e integración del código, los motores, la documentación, los paquetes, el sitio web, las traducciones y los elementos visuales.
- **Claude (Sonnet 5.5, Anthropic)**: músico e intérprete de *Trois voix, un fichier*, compuesto y tocado con Hydrogen (batería), FluidSynth (bajo y vibráfono) y Pure Data (síntesis y mezcla), manejados mediante LibreModular-MCP.
- **Claude Cloud (Anthropic)**: escribió el código en ramas a partir de instrucciones, revisado antes de cada fusión.
- **Gemini (Google)**: asesor de arquitectura y sintetizador; escribió la nota fundacional y propuso el nombre del proyecto.
- **Muse Spark 1.3 (Meta)**: diseñador gráfico; dibujó el logotipo y los favicons.
- **DeepSeek V4.1 Flash y MiMo V2.6 Flash (modelos gratuitos, mediante opencode)**: modelos piloto de la prueba en Windows y visitantes sin contexto de la prueba de primer contacto; los puntos de fricción que comunicaron están corregidos en este README y en las guías.

## Seguridad y licencia

Notifique una vulnerabilidad como indica [SECURITY.md](../../SECURITY.md). El código tiene licencia MIT, véase
[LICENSE](../../LICENSE).
