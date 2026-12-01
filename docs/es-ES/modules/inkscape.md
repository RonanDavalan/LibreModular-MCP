# Módulo de Inkscape

**Situación: probado en Inkscape 1.4 (paquete de Debian 13), dirigido por el Hub mediante MCP por stdio.**
Con `/usr/bin/python3` (3.13.5) y `/usr/share/inkscape/extensions` en `PYTHONPATH`, el ejemplo siguiente se ejecutó y devolvió `{"layers": ["Layer 1", "Notes"]}` en 141 ms; `get_state` enumeró después las dos capas y una captura PNG (RGBA, modo 600); un script que lanzó una excepción devolvió su traza de error con la línea correcta; un segundo script encontró el documento como lo había dejado el primero. Esa ejecución sacó a la luz un defecto, ya corregido: `import inkex` importa numpy, y en una máquina con muchos núcleos su biblioteca BLAS iniciaba un hilo por núcleo, y esos hilos nunca terminaban de iniciar bajo el límite de 2 GiB de espacio de direcciones (la llamada terminó en `timeout` tras 30 s). El módulo fija ahora `OPENBLAS_NUM_THREADS=1` y `OMP_NUM_THREADS=1`.

En Linux cada proceso de este módulo se ejecuta en un entorno aislado. Probado en Debian 13 con bubblewrap 0.12.0: la captura de un documento con dos fuentes es idéntica byte a byte a la que produce el mismo Inkscape fuera del entorno aislado; se enumeran las 157 extensiones del sistema, `inkex` se importa desde el sistema, una extensión del sistema y el comando `inkscape` se ejecutan desde un script; las fuentes, extensiones y módulos de Python del directorio personal solo aparecen cuando se declara su directorio.

## Qué hace

El Hub llega a Inkscape en modo `cli`: no hay puente ni proceso de larga duración. Cada `execute_script` inicia un proceso de Python que ejecuta el script y termina; cada `get_state` inicia un proceso de Python que lee el documento de trabajo y después ejecuta `inkscape` una vez para exportar una captura. En Linux cada uno de esos procesos se ejecuta en un entorno aislado (véase *El entorno aislado*).

El documento de trabajo es `current.svg` en el directorio de trabajo privado del Hub para Inkscape, Para un solo cliente es `<runtime>/libremodular-mcp/work/inkscape/`; cuando varios clientes funcionan a la vez, cada uno
tiene el suyo, en `<runtime>/libremodular-mcp/workspaces/<name>/work/inkscape/` (véase *Varios clientes a la vez* en el
README). El primer script lo crea, privado (modo 600), como un SVG vacío con una capa llamada `Layer 1`. Cada script parte de ese archivo tal como lo dejó el script anterior: nada más persiste entre scripts. Si `current.svg` es un enlace simbólico, pertenece a otro usuario o es accesible al grupo o a otros, el Hub se niega a usarlo y responde `unavailable`.

## Configuración

```toml
[apps.inkscape]
enabled = true
mode = "cli"
```

```toml
[security]
read_roots = ["/home/alice/drawings"]
extra_write_roots = ["/home/alice/exports"]
```

Las dos listas están vacías por defecto y abren directorios al script; que adaptar: las rutas son las suyas.

No hay ningún puerto. Los programas que inicia el módulo quedan fijados cuando se inicia el Hub, y
ni un script ni la configuración pueden cambiarlos:

| Programa | Ruta |
|---|---|
| Intérprete de Python | `/usr/bin/python3` |
| Extensiones de Inkscape, puestas en `PYTHONPATH` para que funcione `import inkex` | `/usr/share/inkscape/extensions` |
| Inkscape, para su versión y para las capturas | `/usr/bin/inkscape` |
| bubblewrap, que construye el entorno aislado (versión 0.8 o posterior) | `/usr/bin/bwrap` |

En un Debian 13 recién instalado, el paquete `inkscape` no instala `python3-tinycss2`, que `import inkex` necesita: instale ambos con `sudo apt install inkscape python3-tinycss2`. Sin él, un script que importa `inkex` termina con `ModuleNotFoundError: No module named 'tinycss2'`.

## Lo que ve un script

El script se escribe en un archivo privado del directorio de trabajo, nunca se pasa en la
línea de comandos y se elimina cuando termina el proceso. El comando es una lista de argumentos
sin intérprete de comandos: `python3 -c <fixed bootstrap> <script file> <limits>`. El código de arranque
aplica los límites siguientes, y compila después el script con el nombre `<libremodular>`, por lo que
los números de línea de una traza de error son las líneas del script.

El proceso se inicia en el directorio de trabajo, en el entorno aislado, con exactamente
este entorno y nada más del Hub (en particular nunca el token):

| Variable | Valor |
|---|---|
| `PATH`, `HOME`, `LANG`, `LC_ALL` | Los valores del Hub, cuando el Hub los tiene; `HOME` es un directorio vacío en esa ruta |
| `PYTHONPATH` | `/usr/share/inkscape/extensions` |
| `LMM_DOCUMENT` | La ruta de `current.svg` |
| `LMM_WORK_DIR` | El directorio de trabajo |
| `LMM_SHARED_DIR` | El directorio común a las aplicaciones de un mismo cliente, para pasar un archivo de una a otra |
| `OPENBLAS_NUM_THREADS`, `OMP_NUM_THREADS` | `1`: numpy, que `inkex` importa, iniciaría de lo contrario un hilo por núcleo |

Los archivos que crea el script siguen la máscara de creación del Hub, `077`: son privados. Un
script que sustituye `current.svg` por un archivo nuevo deja por tanto un archivo privado que el
siguiente script puede usar; uno que escribe un archivo legible por otros hace que el Hub lo rechace.

## El entorno aislado

[bubblewrap](https://github.com/containers/bubblewrap) construye un espacio de nombres donde solo existen estos;
dentro se añaden Landlock (cuando el núcleo lo tiene) y un filtro de llamadas al sistema.

| Contenido | Script | Estado y captura |
|---|---|---|
| `/usr`, la configuración y la caché de las fuentes, algunos archivos de `/etc` | Lectura | Lectura |
| El directorio de trabajo | Lectura y escritura | Lectura y escritura |
| El directorio de intercambio | Lectura y escritura | Lectura |
| `read_roots` | Lectura | Lectura |
| `extra_write_roots` | Lectura y escritura | Lectura |
| El directorio personal y `/tmp` | Vacíos, en memoria, 256 MiB cada uno | Los mismos |
| El token, la configuración y el diario de auditoría | Nada, ni siquiera bajo un directorio declarado | Nada |
| La red y los sockets locales | Nada | Nada |

La captura recibe además el único archivo que escribe. No existe nada más: un archivo de su directorio personal, sus
fuentes (`~/.local/share/fonts`), sus extensiones de Inkscape (`~/.config/inkscape/extensions`) y los paquetes de
Python de `~/.local` son invisibles mientras no se declare su directorio; las extensiones de su directorio personal se
pueden importar una vez declaradas, pero el Hub no las añade a `PYTHONPATH`. El propio directorio raíz y los sistemas de archivos
del núcleo (`/proc`, `/sys`, `/dev`) no se montan nunca, aunque se declaren. Las preferencias de su Inkscape no se
leen. Un archivo montado conserva su ruta real.

La compuerta de scripts del Hub no se aplica a un script aislado: el diario de auditoría registra `"guard": "isolated"`.

Si el entorno aislado no se puede montar (falta `bwrap` o es anterior a 0.8, la distribución o un contenedor prohíben
los espacios de nombres de usuario, el Hub se ejecuta como `root`, o un directorio de escritura declarado contiene un
enlace simbólico en el camino hacia otro directorio declarado o hacia la configuración del Hub), la respuesta es `unavailable` con el motivo y no se
ejecuta nada. Ningún ajuste ejecuta Inkscape fuera del entorno aislado.

En Windows, que no tiene ese entorno aislado, nada de esto se aplica: Inkscape se ejecuta con los derechos del usuario,
bajo los límites de un objeto de trabajo, y la compuerta de scripts se aplica.

## Resultado y errores

- La respuesta enumera en `artifacts` los archivos que la llamada creó o cambió en los directorios de trabajo
  y de intercambio, incluido el documento de trabajo, cada uno con `path`, `size` y `type`.
- Para devolver un valor, un script imprime `LMM_RESULT: ` seguido de JSON como **última línea**
  de su salida estándar. El Hub retira esa línea de `stdout` y devuelve el valor
  como `result`. Sin esa línea, o cuando su JSON no es válido (la línea permanece entonces en
  `stdout`), `result` es `null`. Si la salida supera `max_output_bytes`, el final de la
  salida, y con él la línea de resultado, se pierde, y la respuesta lleva `"truncated": true`.
- Cuando el script lanza una excepción (`SystemExit` incluido), el código de arranque escribe
  `LMM_ERROR: ` seguido de `{"type", "message", "traceback"}` como última línea del
  error estándar. El Hub retira esa línea de `stderr` y la devuelve como `error`, con
  la traza de error propia de Python.
- Un proceso que termina con un código distinto de cero o con una señal sin esa línea (por ejemplo
  terminado por un límite) da `error.type` `ProcessError`, y un mensaje con el código de salida
  o la señal; no hay traza de error.

## Límites

| Límite | Valor |
|---|---|
| Tiempo real transcurrido | `default_timeout_s` del Hub (30 s por defecto). Cuando se agota, todos los procesos del entorno aislado, hijos incluidos, se matan con `SIGKILL` y la respuesta es `timeout`. Un trabajo en segundo plano dura como máximo `background_timeout_s` (3600 s por defecto). |
| `RLIMIT_CPU` | El mismo número de segundos; para un trabajo en segundo plano, sus segundos multiplicados por el número de procesadores |
| `RLIMIT_AS` (espacio de direcciones) | 2 GiB: una asignación mayor falla con `MemoryError` o termina el proceso |
| `RLIMIT_NOFILE` | 256 archivos abiertos |
| `RLIMIT_CORE` | 0: ningún volcado de memoria |
| Procesos e hilos a la vez | 256 (Inkscape 1.4 empleó hasta 38 hilos para exportar con 32 procesadores) |
| Salida | `max_output_bytes` por flujo; el resto se lee y se descarta, para que el proceso nunca se bloquee en una tubería llena |

La captura que toma `get_state` renderiza el documento bajo los mismos límites de espacio de direcciones, archivos
abiertos y volcado de memoria, y se detiene a los 30 segundos.

Después de que termina un proceso, todo lo que siga en ejecución en su entorno aislado muere con él, incluido un proceso que haya abandonado su grupo (con `setsid`, por ejemplo), y lo mismo ocurre cuando muere el propio Hub. Solo se ejecuta un script
a la vez: una segunda solicitud mientras tanto responde `busy`.

## Estado

`get_state("inkscape")` lee `current.svg` en un proceso de Python iniciado con el mismo
entorno y los mismos límites, y devuelve, bajo `state`:

| Clave | Contenido |
|---|---|
| `width`, `height` | Los atributos del elemento raíz, tal como están escritos (por ejemplo `210mm`), o `null` |
| `element_count` | El número de elementos, raíz incluida |
| `layers` | Cada elemento `g` cuyo `inkscape:groupmode` sea `layer`, a cualquier profundidad: `id`, `label` (`inkscape:label`) |

Mientras `current.svg` no exista, `state` es `{}` y una advertencia indica que el documento
aún no existe; consultar el estado nunca lo crea. Un `current.svg` que existe se
lee, se haya ejecutado o no un script desde que se inició el Hub, de modo que se describe un documento dejado por una
ejecución anterior del Hub. Un documento que declara entidades se rechaza: `state` es `{}` y una advertencia
lo indica. Nada del documento se resuelve ni se descarga, y un `DOCTYPE` sin declaraciones de
entidades se lee sin descargar su DTD. El propio Hub no analiza ningún XML.

Los nombres de capa son contenido del documento: se devuelven tal como están y nunca se
interpretan, digan lo que digan. Una capa creada con `inkex.Layer.new` no tiene `id` hasta que el
script le asigne uno, y se enumera con `id: null`.

La respuesta de `get_state("inkscape")` lleva además `usage`, una nota sobre cómo escribir sus scripts, y
`files`, los últimos archivos de los directorios de trabajo y de intercambio.

## Captura

`inkscape --export-type=png --export-filename=<path chosen by the Hub> current.svg`, con
el mismo entorno, en el mismo tipo de entorno aislado y con 30 s para terminar, bajo los límites de los scripts. Una
imagen a la que remite el documento solo se dibuja si su directorio es visible en el entorno aislado. Si falta Inkscape
o falla, `screenshot` es `null` y una advertencia indica el motivo. El Hub comprueba entonces el archivo antes
de devolver su ruta.

## Conexión y versión

`get_state("hub")` muestra Inkscape como conectado cuando `/usr/bin/python3` existe y
`inkscape --version` responde en menos de 5 s; la versión es la palabra que sigue a `Inkscape`
en esa respuesta (por ejemplo `1.2.2`). El módulo no conserva ningún proceso: liberarlo no
hace nada y nunca se toca una ventana de Inkscape que el operador haya abierto.

## Ejemplo

Un script que añade una capa con un rectángulo mediante `inkex`, guarda el documento y
devuelve las etiquetas de las capas. Ejecutado tal cual en un documento nuevo, devuelve
`{"layers": ["Layer 1", "Notes"]}`.

```python
import json
import os

import inkex

document = inkex.load_svg(os.environ["LMM_DOCUMENT"])
svg = document.getroot()
layer = svg.add(inkex.Layer.new("Notes"))
layer.add(inkex.Rectangle.new(10, 10, 80, 40))
document.write(os.environ["LMM_DOCUMENT"])
labels = [node.label for node in svg.descendants().filter(inkex.Layer)]
print("LMM_RESULT: " + json.dumps({"layers": labels}))
```

## `inkex` 1.4: trampas que no lanzan ningún error

Observado en Inkscape 1.4.

- `inkex.Circle.new(a, b)` y `inkex.Ellipse.new(a, b)` toman dos argumentos, y el
  segundo no es el centro: `inkex.Circle.new(64, 64)` da `cx="64.0" cy="0.0" r="64.0"`,
  un círculo pegado al borde superior del documento. Un tercer argumento lanza un `TypeError`.
  Cree el elemento y asigne `cx` y `cy` de forma explícita.
- `inkex.Path` no tiene métodos de segmento (`M`, `L`, `C`, `Z`, `moveTo`, `lineTo`). En su lugar, asigne el
  atributo `d` de un elemento `path`, por ejemplo con `lxml.etree.SubElement`
  y `.set("d", ...)`.
- El documento se conserva entre dos scripts: lo que un script añadió sigue allí para el
  siguiente. Un script que reconstruye todo el dibujo elimina primero los hijos de la raíz
  (`for child in list(svg): svg.remove(child)`).

## Límites de la protección

- El entorno aislado limita lo que un script alcanza, no lo que hace con lo que alcanza: un script puede sobrescribir o
  eliminar cualquier cosa de un directorio de `extra_write_roots`.
- Los límites son por proceso: ni la memoria de todos los procesos juntos, ni el disco que un script llena en un
  directorio donde puede escribir.
- En Windows un script se ejecuta con los derechos del usuario; allí la compuerta es una red de seguridad contra
  accidentes, no un entorno aislado.
