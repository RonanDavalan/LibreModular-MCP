---
title: LIBREMODULAR-MCP
section: 1
header: LibreModular-MCP
---

# NOMBRE

libremodular-mcp - servidor MCP que permite a un modelo de lenguaje manejar aplicaciones de escritorio ejecutando scripts en ellas

# SINOPSIS

**libremodular-mcp** [**serve**]

**libremodular-mcp init** [**--rotate**]

**libremodular-mcp engines**

**libremodular-mcp apps** {**list**|**enable** _nombre_|**disable** _nombre_}

**libremodular-mcp** {**-h**|**--help**|**-V**|**--version**}

# DESCRIPCIÓN

**libremodular-mcp** es el Hub: un único binario que habla el Model Context Protocol por su entrada y su salida estándar, y da al modelo dos herramientas, **execute_script** y **get_state**. El Hub envía un
script al puente de la aplicación que nombra *target_app*, o lo ejecuta como un proceso del motor de ese nombre, y devuelve lo que el script ha impreso, su resultado o la traza de error de la propia aplicación. Un puente es un archivo Python que se ejecuta dentro
de la aplicación o a su lado; el Hub no inicia ninguno, salvo el puente de LibreOffice, que **libremodular-launch**(1) inicia a petición.

Cada proceso de los motores (los destinos cuyo modo es **cli**: **inkscape**, **python**, **bash**, **lua**, **nodejs**, **ruby**, **povray**, **openscad**, **graphviz**, **lilypond**, **gnuplot**, **pdf**, **hydrogen**, **puredata**, **fluidsynth**, **ffmpeg**, **imagemagick**, **sox**, **lv2**, **csound**, **abc**, **espeak**, **festival**, **piper**, **gmic**, **asymptote**, **rawtherapee**, **darktable**, **godot**, **kicad**, **ngspice**, **pymol**, **stellarium**, **prusaslicer**, **reaper**, **solidcraft**, **scribus**, **latex**, **drawio** y **dia**) se ejecuta en un entorno aislado que construye **bwrap**(1), versión 0.8 o posterior: ve los archivos del sistema que necesita, sus directorios de trabajo y de intercambio, y los directorios de **read_roots** (lectura) y **extra_write_roots** (lectura y escritura) de la configuración; no tiene red y su directorio personal está vacío; nunca se le muestran el token, la configuración ni el diario de auditoría. Cuando el entorno aislado no se puede montar, el destino responde **unavailable** con el motivo. En Windows, que no tiene ese entorno aislado, **inkscape** se ejecuta sin él y los demás motores no están disponibles.

Un script de un destino cuyo modo es **cli** y que puede durar más que **default_timeout_s** se envía con **background** a verdadero: **execute_script** responde enseguida con el estado **running** y un **job**, y **get_state** con el destino **job:**_id_ devuelve el mismo objeto, todavía **running** y después definitivo. Un trabajo pasa los controles de cualquier llamada, dura como máximo **background_timeout_s**, termina con el Hub y escribe una línea en el diario de auditoría cuando empieza y otra cuando termina, ambas con la clave **job**. Las respuestas de los 32 últimos trabajos terminados se conservan en memoria. Una aplicación conectada por un puente ejecuta un script cada vez y rechaza un trabajo.

Un cliente MCP inicia el Hub con el argumento **serve**. Ninguna aplicación está activada mientras usted no la pida con **apps enable** o no ponga **enabled = true** para ella en el archivo de configuración; un destino que no está activado no se lista al modelo y sus scripts se rechazan.

# COMANDOS

**serve**
:   Sirve MCP por la entrada y la salida estándar. Es el valor por defecto cuando no se da ningún comando. Si el token no existe, el primer inicio lo crea junto con la configuración de ejemplo, como **init**, sin mostrar el token, y dice por su salida de errores que no hay nada activado y cómo activar algo. El Hub se niega a iniciarse cuando los permisos del token son demasiado amplios o
    cuando **XDG_RUNTIME_DIR** no está definida.

**init**
:   Crea el directorio de configuración, una configuración de ejemplo con todas las aplicaciones desactivadas y el token que los puentes comprueban. Se ejecuta una sola vez. Nunca sobrescribe la
    configuración y conserva un token existente.

**engines**
:   Enumera los motores que lleva el binario, dice cuáles encuentran su programa en esta máquina y muestra las líneas de configuración que los activan. La orden no lee ni la configuración ni el token, y no cambia nada.

**apps**
:   Elige lo que el modelo puede tocar. **apps list** dice para cada destino si está activado o desactivado, y señala un destino activado cuyo programa no se encuentra. **apps enable** _nombre_ y **apps disable** _nombre_ sustituyen la línea **enabled** de la sección de ese destino en el archivo de configuración, conservan todas las demás líneas, los comentarios y el orden, escriben el archivo de nuevo con modo 600 y rechazan un nombre que no es un destino diciendo los nombres válidos. Un Hub que ya está en marcha conserva su elección anterior: reinicie el cliente MCP. Un script enviado a una aplicación unida por un puente se ejecuta con sus derechos y puede reescribir el archivo de configuración; el cambio llega al próximo Hub que se inicie.

# OPCIONES

**--rotate**
:   Con **init**: sustituye el token existente. Cada puente en ejecución conserva el token anterior y debe reiniciarse.

**-h**, **--help**
:   Muestra la ayuda y termina.

**-V**, **--version**
:   Muestra *libremodular-mcp* seguido de la versión y termina.

# ARCHIVOS

*$XDG_CONFIG_HOME/libremodular-mcp/config.toml*
:   La configuración, modo 600. La ubicación por defecto es *~/.config/libremodular-mcp/config.toml*. Su sección **[hub]** limita tamaños y tiempos: **default_timeout_s** (30) es el tiempo que una llamada espera su script, como máximo **max_timeout_s** (300); **max_background_jobs** (4, de 0 a 64) es el número de trabajos en segundo plano que pueden ejecutarse a la vez, 0 los rechaza todos; **background_timeout_s** (3600, al menos **default_timeout_s**) es el tiempo que puede durar un trabajo, que la descripción de un motor puede acortar; **max_script_bytes** (262 144) es el mayor script aceptado; **max_output_bytes** (1 048 576) acota lo que un script ha impreso y devuelto, y un estado, y la respuesta dice **truncated** cuando se ha cortado algo. Su sección **[security]** contiene **read_roots**, los directorios absolutos que los motores aislados pueden leer, vacía por defecto, y **extra_write_roots**, los que pueden escribir.

*$XDG_CONFIG_HOME/libremodular-mcp/token*
:   El token de los puentes, modo 600. Nunca se muestra.

*$XDG_STATE_HOME/libremodular-mcp/audit.jsonl*
:   El diario de auditoría, una línea por llamada a una herramienta, modo 600. La ubicación por defecto es *~/.local/state/libremodular-mcp/audit.jsonl*. Una llamada se rechaza cuando el diario ya no tiene sitio para su línea, por ejemplo con el disco lleno.

*$XDG_RUNTIME_DIR/libremodular-mcp/*
:   Archivos volátiles, modo 700: los directorios de trabajo, el directorio de intercambio y las capturas. Un Hub solo usa este directorio; cada otro Hub que funciona al mismo tiempo usa *workspaces/* seguido del nombre de su espacio de trabajo. Una captura de pantalla de más de 20 MiB se rechaza, se conservan 50 como máximo y ninguna de más de una hora.

*/usr/share/libremodular-mcp/bridges/*
:   Los puentes que instala el paquete: *gimp_bridge.py*, *krita_bridge.py*, *blender_bridge.py*, *uno_bridge.py* y *jack_bridge.py*, propiedad de root y legibles por todos. La guía de cada aplicación, en
    */usr/share/doc/libremodular-mcp/docs/modules/*, dice cómo iniciar su puente. Un puente sigue ejecutando el código con el que se inició: reinícielo después de una actualización.

*/usr/share/doc/libremodular-mcp/*
:   El README y las guías, entre ellas *docs/GUIDE_LLM.md*, que un modelo lee antes de usar las herramientas.

# ENTORNO

**XDG_RUNTIME_DIR**
:   La exige **serve**. Una sesión de escritorio la define.

**LIBREMODULAR_WORKSPACE**
:   El espacio de trabajo de este Hub, de 1 a 32 letras, cifras, *-* o *_*. Sin ella, **serve** toma el primero libre. Se niega a iniciar mientras otro Hub en marcha tenga ese espacio de trabajo.

**XDG_CONFIG_HOME**, **XDG_STATE_HOME**
:   Directorios base de la configuración y del diario. Cuando no están definidas, **HOME** da *~/.config* y *~/.local/state*.

# CÓDIGOS DE SALIDA

**0**
:   Éxito.

**1**
:   Un fallo: ningún directorio base utilizable, un token ausente o no seguro, un archivo que no se puede escribir.

**2**
:   Una línea de comandos incorrecta.

# EJEMPLOS

Crear la configuración y el token:

```sh
libremodular-mcp init
```

Declarar el Hub en un cliente MCP: el comando es */usr/bin/libremodular-mcp* con el argumento **serve**.

# DISPONIBILIDAD

La versión 0.3.0 está empaquetada para Debian y Ubuntu, Fedora, openSUSE Leap y Arch Linux; su instalación, su uso, la actualización desde la 0.2.1 y su retirada se validaron en una máquina virtual de cada versión que indica el README y, para Debian 13, en dos máquinas físicas. Instale el paquete de su familia:

```sh
sudo apt install ./libremodular-mcp_*_amd64.deb
sudo dnf install ./libremodular-mcp-*.fc*.x86_64.rpm
sudo zypper install --allow-unsigned-rpm ./libremodular-mcp-*.leap*.x86_64.rpm
sudo pacman -U ./libremodular-mcp-*-x86_64.pkg.tar.zst
```

# VÉASE TAMBIÉN

**libremodular-launch**(1), **bwrap**(1)
