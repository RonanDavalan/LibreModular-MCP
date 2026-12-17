"""Adaptateur Blender : les noms qu'un script reçoit, et comment l'état de Blender est lu.

Pourquoi ce module existe
Le `bpy` de Blender doit être utilisé depuis le fil principal de Blender, qu'un autre fil ne peut
atteindre que par un minuteur avec l'interface, ou, sans interface, que si le fil principal lui cède la
main (`serve_main_thread`). Ce fichier est le seul endroit qui le sait, pour que le cœur reste le même
pour toutes les applications.
"""

import array
import contextlib
import functools
import json
import os
import queue
import shutil
import subprocess
import tempfile
import threading
import time

DEFAULT_PORT = 9303
# Combien de fois, en secondes, le minuteur du fil principal de Blender cherche du travail.
_POLL_INTERVAL = 0.05
# Les opérateurs qui remplacent toute la base de données ouverte : appelés par un script du pont, ils
# terminent Blender 4.3.2 par une violation de segmentation et le Hub répond `unavailable`.
_REPLACING_OPERATORS = (
    "wm.open_mainfile",
    "wm.revert_mainfile",
    "wm.read_homefile",
    "wm.read_factory_settings",
)
# La capture : la scène est écrite dans un fichier à part et rendue par un second Blender, pour ne rien
# changer à la session ouverte, ni ses réglages ni l'image de son dernier rendu.
_CAPTURE_SWITCH = "LIBREMODULAR_BLENDER_CAPTURE"
_CAPTURE_LONG_SIDE = 640
_CAPTURE_SAMPLES = 16
# En dessous du délai par défaut du Hub pour `get_state` (30 s).
_CAPTURE_TIMEOUT = 20
# Les images peintes et non enregistrées ne sont pas dans la copie : leurs pixels passent à côté, jusqu'à
# ce total (une image de 4096 x 4096), pour ne pas remplir la mémoire du répertoire volatil.
_CAPTURE_UNSAVED_PIXELS = 4096 * 4096
# Le timelapse : seul l'utilisateur le règle, avec le dossier qui reçoit les sessions.
_TIMELAPSE_SWITCH = "LIBREMODULAR_BLENDER_TIMELAPSE"
_TIMELAPSE_LONG_SIDE = 1280
_TIMELAPSE_SAMPLES = 32
# La marge autour de l'objet cadré, en part de la distance de la caméra ou de son échelle.
_TIMELAPSE_MARGIN = 0.08
# Cycles sur le processeur : pas de shaders à compiler au premier rendu (EEVEE en mettait 29 s), et
# aucun écran nécessaire. Une scène en Workbench garde son moteur, qui lit d'autres couleurs.
# Ce que les deux seconds Blender partagent : rendre leurs pixels aux images non enregistrées et régler
# un rendu qui ne dépend d'aucun écran ni d'aucun réglage de la session.
_COPY_SCRIPT = """
import array, bpy, json, os, sys


def restore_images(folder):
    with open(os.path.join(folder, "images.json"), encoding="utf-8") as listing:
        unsaved = json.load(listing)
    for index, (image_name, width, height) in enumerate(unsaved):
        image = bpy.data.images.get(image_name)
        if image is None:
            continue
        if tuple(image.size) != (width, height):
            image.scale(width, height)
        values = array.array("f")
        with open(os.path.join(folder, "%d.pixels" % index), "rb") as handle:
            values.frombytes(handle.read())
        image.pixels.foreach_set(values)
        image.update()


def set_render(scene, width, height, samples):
    render = scene.render
    if render.engine != "BLENDER_WORKBENCH":
        render.engine = "CYCLES"
        scene.cycles.device = "CPU"
        scene.cycles.samples = samples
        scene.cycles.use_denoising = False
    render.resolution_x, render.resolution_y = width, height
    render.resolution_percentage = 100
    # Les nœuds de sortie de fichier du compositeur écriraient chez l'utilisateur.
    render.use_compositing = False
    render.use_sequencer = False
    render.use_border = False
    render.use_multiview = False
    render.use_file_extension = False
    render.image_settings.file_format = "PNG"


def scaled_size(scene, long_side, only_down):
    render = scene.render
    width = render.resolution_x * render.resolution_percentage / 100
    height = render.resolution_y * render.resolution_percentage / 100
    ratio = long_side / max(width, height)
    if only_down:
        ratio = min(1.0, ratio)
    return width * ratio, height * ratio
"""
_CAPTURE_SCRIPT = (
    _COPY_SCRIPT
    + """
name, target, long_side, samples = sys.argv[sys.argv.index("--") + 1:]
scene = bpy.data.scenes[name]
restore_images(os.path.dirname(bpy.data.filepath))
width, height = scaled_size(scene, int(long_side), True)
set_render(scene, max(4, round(width)), max(4, round(height)), int(samples))
scene.render.filepath = target
bpy.ops.render.render(write_still=True, scene=name)
"""
)
# Toutes les étapes sont rendues avec la même caméra, tirée de la dernière : l'objet terminé.
_TIMELAPSE_SCRIPT = (
    _COPY_SCRIPT
    + """
import mathutils

GEOMETRY = {"MESH", "CURVE", "SURFACE", "META", "FONT", "CURVES", "POINTCLOUD", "VOLUME"}


def open_step(folder):
    bpy.ops.wm.open_mainfile(
        filepath=os.path.join(folder, "scene.blend"), load_ui=False, use_scripts=False
    )
    restore_images(folder)
    with open(os.path.join(folder, "scene.json"), encoding="utf-8") as handle:
        return bpy.data.scenes[json.load(handle)]


def corners(scene, wanted):
    graph = bpy.context.evaluated_depsgraph_get()
    points, found = [], set()
    for instance in graph.object_instances:
        item = instance.object
        if item.type not in GEOMETRY or item.original.hide_render:
            continue
        names = {item.name}
        if instance.parent is not None:
            names.add(instance.parent.name)
        if wanted and not names & wanted:
            continue
        found |= names & wanted
        points.extend(instance.matrix_world @ mathutils.Vector(point) for point in item.bound_box)
    if wanted - found:
        raise RuntimeError("no visible geometry named " + ", ".join(sorted(wanted - found)))
    if not points:
        raise RuntimeError("the last step has no visible geometry to frame")
    return points


def shared_camera(scene, wanted):
    source = scene.camera
    lens = {"type": "PERSP", "lens": 50.0, "sensor_width": 36.0, "sensor_height": 24.0, "sensor_fit": "AUTO"}
    if source is not None and source.type == "CAMERA":
        for key in lens:
            lens[key] = getattr(source.data, key)
        if lens["type"] != "ORTHO":
            lens["type"] = "PERSP"
        rotation = source.matrix_world.to_quaternion()
    else:
        rotation = mathutils.Vector((-1.0, 1.0, -0.7)).to_track_quat("-Z", "Y")
    points = corners(scene, wanted)
    data = bpy.data.cameras.new("timelapse")
    for key, value in lens.items():
        setattr(data, key, value)
    camera = bpy.data.objects.new("timelapse", data)
    camera.rotation_mode = "QUATERNION"
    camera.rotation_quaternion = rotation
    scene.collection.objects.link(camera)
    bpy.context.window.scene = scene
    bpy.context.view_layer.update()
    flat = [value for point in points for value in point]
    location, scale = camera.camera_fit_coords(bpy.context.evaluated_depsgraph_get(), flat)
    centre = sum(points, mathutils.Vector()) / len(points)
    radius = max((point - centre).length for point in points)
    back = rotation @ mathutils.Vector((0.0, 0.0, 1.0))
    distance = (location - centre).dot(back)
    if lens["type"] == "ORTHO":
        # Une caméra orthographique cadre par son échelle ; le recul la garde hors de l'objet.
        data.ortho_scale = scale * (1 + _MARGIN)
        location = location + back * max(0.0, 2 * radius - distance)
    else:
        location = location + back * distance * _MARGIN
    distance = (location - centre).dot(back)
    data.clip_start = max(0.001, (distance - radius) / 2)
    data.clip_end = (distance + radius) * 4 + 1000
    return lens, data.ortho_scale, data.clip_start, data.clip_end, location, rotation


def place_camera(scene, settings):
    lens, ortho_scale, clip_start, clip_end, location, rotation = settings
    data = bpy.data.cameras.new("timelapse")
    for key, value in lens.items():
        setattr(data, key, value)
    data.ortho_scale, data.clip_start, data.clip_end = ortho_scale, clip_start, clip_end
    camera = bpy.data.objects.new("timelapse", data)
    camera.rotation_mode = "QUATERNION"
    camera.rotation_quaternion = rotation
    camera.location = location
    scene.collection.objects.link(camera)
    scene.camera = camera
    for marker in list(scene.timeline_markers):
        marker.camera = None


def pixels_of(path):
    image = bpy.data.images.load(path, check_existing=False)
    values = array.array("f", bytes(4 * len(image.pixels)))
    image.pixels.foreach_get(values)
    bpy.data.images.remove(image)
    return values


def report(target, **values):
    with open(os.path.join(target, "status.tmp"), "w", encoding="utf-8") as handle:
        json.dump(values, handle)
    os.replace(os.path.join(target, "status.tmp"), os.path.join(target, "status.json"))


arguments = sys.argv[sys.argv.index("--") + 1:]
target, long_side, samples, wanted = arguments[:4]
long_side, samples, wanted = int(long_side), int(samples), set(json.loads(wanted))
steps = arguments[4:]
last = open_step(steps[-1])
# Des dimensions paires : le codage vidéo courant (yuv420p) les exige.
width, height = (max(4, 2 * round(side / 2)) for side in scaled_size(last, long_side, False))
set_render(last, width, height, samples)
settings = shared_camera(last, wanted)
current, previous, kept = os.path.join(target, "current.png"), None, 0
for number, folder in enumerate(steps, 1):
    scene = open_step(folder)
    set_render(scene, width, height, samples)
    scene.render.film_transparent = False
    place_camera(scene, settings)
    scene.render.filepath = current
    bpy.ops.render.render(write_still=True, scene=scene.name)
    values = pixels_of(current)
    if values != previous:
        kept += 1
        os.replace(current, os.path.join(target, "frame_%04d.png" % kept))
        previous = values
    report(target, status="running", steps=len(steps), rendered=number, kept=kept)
if os.path.exists(current):
    os.remove(current)
report(target, status="done", steps=len(steps), rendered=len(steps), kept=kept)
"""
).replace("_MARGIN", repr(_TIMELAPSE_MARGIN))
_REFUSAL = (
    "bpy.ops.%s cannot run from a bridge script: it ends Blender. Start Blender on the file "
    "instead (blender -b <file>.blend --python <boot file>)."
)


def _bpy():
    """Le module bpy, ou None quand ce processus ne peut pas le charger."""
    try:
        import bpy
    except Exception:
        return None
    return bpy


def _timers_run(bpy):
    """Dit si un minuteur enregistré ici s'exécutera jamais : seulement dans Blender avec son
    interface. En mode arrière-plan, et quand `bpy` est le paquet autonome, aucune boucle
    d'événements n'exécute de minuteurs, et un appel mis en file attendrait indéfiniment."""
    app = getattr(bpy, "app", None)
    if app is None or getattr(app, "background", True) is not False:
        return False
    timers = getattr(app, "timers", None)
    return timers is not None and callable(getattr(timers, "register", None))


def _selected(item):
    try:
        return bool(item.select_get())
    except Exception:
        return False


class BlenderAdapter:
    """Ce dont le cœur a besoin de Blender. Chaque appel dans Blender se fait dans une méthode, pour
    que ce fichier se charge sans Blender."""

    app = "blender"

    def __init__(self):
        self._pending = queue.Queue()
        self._polling = False
        self._serving = None
        self._serving_lock = threading.Lock()
        # Lu une seule fois : un script qui change os.environ n'allume ni ne déplace le timelapse.
        self._timelapse = os.environ.get(_TIMELAPSE_SWITCH) or None
        self._session = None
        self._steps = []
        self._render = None
        bpy = _bpy()
        # Enregistré une fois, depuis le fil qui construit l'adaptateur : dans Blender, le fil principal qui
        # exécute le fichier du pont. Les autres fils n'utilisent que la file.
        if (
            bpy is not None
            and threading.current_thread() is threading.main_thread()
            and _timers_run(bpy)
        ):
            bpy.app.timers.register(self._drain, first_interval=0.0, persistent=True)
            self._polling = True

    def _drain(self):
        while True:
            try:
                task = self._pending.get_nowait()
            except queue.Empty:
                return _POLL_INTERVAL
            task()

    @contextlib.contextmanager
    def script_scope(self):
        """Pendant un script, un opérateur qui remplace la base de données lève `RuntimeError` au lieu de
        terminer Blender. Le point de passage de tous les opérateurs est `bpy.ops._op_call` : un
        `getattr` ou un alias ne le contourne pas."""
        operators = getattr(_bpy(), "ops", None)
        call = getattr(operators, "_op_call", None)
        if call is None:
            yield
            return

        def guarded(idname, *arguments, **keywords):
            if idname in _REPLACING_OPERATORS:
                raise RuntimeError(_REFUSAL % idname)
            return call(idname, *arguments, **keywords)

        operators._op_call = guarded
        try:
            yield
        finally:
            operators._op_call = call

    def app_version(self):
        bpy = _bpy()
        if bpy is None:
            return "unknown"
        try:
            text = bpy.app.version_string
        except Exception:
            return "unknown"
        # « 4.2.3 LTS » se lit « 4.2.3 ».
        words = text.split() if isinstance(text, str) else []
        return words[0] if words else "unknown"

    def namespace(self):
        bpy = _bpy()
        if bpy is None:
            return {}
        names = {"bpy": bpy}
        if self._timelapse is not None:
            names["lmm_timelapse"] = self._render_timelapse
        return names

    def after_script(self):
        """Après un script réussi, garde une copie de la scène quand l'utilisateur a réglé le timelapse.
        Rend un avertissement quand la copie n'a pas pu être faite, sans rien changer à la réponse."""
        if self._timelapse is None:
            return None
        try:
            self._keep_step()
        except Exception as error:
            return "timelapse step not kept: %s: %s" % (type(error).__name__, error)
        return None

    def _keep_step(self):
        bpy = _bpy()
        scene = bpy.context.scene if bpy is not None else None
        if scene is None:
            return
        if self._session is None:
            if not os.path.isabs(self._timelapse):
                raise RuntimeError("%s must be an absolute directory" % _TIMELAPSE_SWITCH)
            os.makedirs(self._timelapse, mode=0o700, exist_ok=True)
            self._session = tempfile.mkdtemp(
                prefix=time.strftime("session-%Y%m%d-%H%M%S-"), dir=self._timelapse
            )
        folder = os.path.join(self._session, "step-%04d" % (len(self._steps) + 1))
        os.mkdir(folder, 0o700)
        try:
            _write_copy(bpy, scene, folder)
            with open(os.path.join(folder, "scene.json"), "w", encoding="utf-8") as handle:
                json.dump(scene.name, handle)
        except BaseException:
            # Ce dossier vient d'être créé ici : une étape incomplète ferait échouer tout le rendu.
            shutil.rmtree(folder, ignore_errors=True)
            raise
        self._steps.append(folder)

    def _render_timelapse(self, folder, objects=None):
        """`lmm_timelapse` d'un script : lance le rendu de toutes les étapes dans un dossier neuf sous
        `folder` et rend la main aussitôt."""
        if self._render is not None and self._render[0].poll() is None:
            raise RuntimeError("a timelapse render is already running: read get_state until it ends")
        if isinstance(objects, str):
            objects = [objects]
        wanted = [str(name) for name in objects or ()]
        # La scène telle qu'elle est maintenant est l'objet terminé, script en cours compris.
        self._keep_step()
        if not self._steps:
            raise RuntimeError("there is no scene to render")
        frames = tempfile.mkdtemp(prefix="timelapse-", dir=os.path.abspath(folder))
        command = [
            _bpy().app.binary_path,
            "--background",
            "--factory-startup",
            "--disable-autoexec",
            "--python-exit-code",
            "1",
            "--python-expr",
            _TIMELAPSE_SCRIPT,
            "--",
            frames,
            str(_TIMELAPSE_LONG_SIDE),
            str(_TIMELAPSE_SAMPLES),
            json.dumps(wanted),
            *self._steps,
        ]
        with open(os.path.join(frames, "render.log"), "wb") as log:
            process = subprocess.Popen(
                command,
                stdin=subprocess.DEVNULL,
                stdout=log,
                stderr=subprocess.STDOUT,
                creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
            )
        self._render = (process, frames, len(self._steps))
        return {"frames": frames, "steps": len(self._steps)}

    def _timelapse_state(self):
        render = None
        if self._render is not None:
            process, frames, steps = self._render
            # Le processus est interrogé avant son rapport : fini, il a écrit tout ce qu'il écrira.
            code = process.poll()
            render = {"frames": frames, "status": "running", "steps": steps, "rendered": 0, "kept": 0}
            with contextlib.suppress(OSError, ValueError):
                with open(os.path.join(frames, "status.json"), encoding="utf-8") as handle:
                    render.update(json.load(handle))
            if code is not None and render["status"] != "done":
                render["status"] = "failed"
                output = ""
                with contextlib.suppress(OSError):
                    path = os.path.join(frames, "render.log")
                    with open(path, encoding="utf-8", errors="replace") as handle:
                        output = handle.read()
                render["error"] = _reason(output, code)
        state = {"folder": self._session, "steps": len(self._steps), "render": render}
        if not os.path.isabs(self._timelapse):
            state["error"] = "%s must be an absolute directory" % _TIMELAPSE_SWITCH
        return state

    def serve_main_thread(self, finished):
        """Sans interface, exécute dans le fil appelant les appels que le pont met en file, jusqu'à ce que
        `finished()` soit vrai. Le fichier de démarrage appelle `serve_main_thread()` du cœur depuis le
        fil principal de Blender : un opérateur de rendu ne s'exécute que là."""
        with self._serving_lock:
            self._serving = threading.current_thread()
        try:
            while not finished():
                try:
                    task = self._pending.get(timeout=_POLL_INTERVAL)
                except queue.Empty:
                    continue
                task()
        finally:
            with self._serving_lock:
                self._serving = None
            # Un appel mis en file entre la dernière boucle et l'arrêt du service ne doit pas attendre sans fin.
            while True:
                try:
                    task = self._pending.get_nowait()
                except queue.Empty:
                    break
                task()

    def run_on_main(self, function):
        """Exécute `function` dans le fil principal de Blender et rend sa valeur ou son exception. Sans
        boucle qui serve (ni minuterie de l'interface ni `serve_main_thread`), ou depuis le fil qui sert,
        c'est un appel direct."""
        with self._serving_lock:
            serving = self._serving
            queued = self._polling or serving is not None
            if queued and (
                threading.current_thread() is threading.main_thread()
                or threading.current_thread() is serving
            ):
                queued = False
            if queued:
                done = threading.Event()
                outcome = {}

                def task():
                    try:
                        outcome["value"] = function()
                    except BaseException as error:  # relevée dans le fil qui attend
                        outcome["error"] = error
                    finally:
                        done.set()

                self._pending.put(task)
        if not queued:
            return function()
        done.wait()
        if "error" in outcome:
            raise outcome["error"]
        return outcome.get("value")

    def state(self):
        bpy = _bpy()
        if bpy is None:
            return {}
        scene = bpy.context.scene
        extra = {} if self._timelapse is None else {"timelapse": self._timelapse_state()}
        if scene is None:
            return {
                "scene": None,
                "objects": [],
                "selected_objects": [],
                "frame_range": None,
                "render_engine": None,
                **extra,
            }
        items = list(scene.objects)
        return {
            **extra,
            "scene": scene.name,
            "objects": [{"name": item.name, "type": item.type} for item in items],
            "selected_objects": [item.name for item in items if _selected(item)],
            "frame_range": {"start": scene.frame_start, "end": scene.frame_end},
            "render_engine": scene.render.engine,
        }

    def screenshot(self, path):
        """Écrit la scène active dans un dossier à côté de `path` et rend la fonction qui la rend en PNG
        dans un second Blender. Le cœur l'appelle hors du fil principal, pour que l'interface reste
        utilisable. Faux quand l'opérateur a coupé la capture ou sans scène."""
        bpy = _bpy()
        if bpy is None or os.environ.get(_CAPTURE_SWITCH) == "0":
            return False
        scene = bpy.context.scene
        if scene is None:
            return False
        if scene.camera is None:
            raise RuntimeError("the scene has no active camera, so there is nothing to render")
        folder = tempfile.mkdtemp(prefix="blender-capture-", dir=os.path.dirname(path))
        try:
            _write_copy(bpy, scene, folder)
        except BaseException:
            shutil.rmtree(folder, ignore_errors=True)
            raise
        return functools.partial(_render_copy, bpy.app.binary_path, folder, scene.name, path)


def _write_copy(bpy, scene, folder):
    """Écrit dans `folder` la scène telle que l'utilisateur la voit, sans rien changer à la session."""
    # Ce que l'utilisateur voit d'un objet en mode édition n'est pas encore dans son maillage.
    for item in scene.objects:
        if getattr(item, "mode", None) == "EDIT":
            item.update_from_editmode()
    _write_unsaved_images(bpy, folder)
    bpy.data.libraries.write(os.path.join(folder, "scene.blend"), {scene}, path_remap="ABSOLUTE")


def _reason(output, code):
    """La dernière ligne d'erreur de la sortie d'un second Blender, sinon son code de sortie."""
    # Après sa trace, Blender recopie tout le script fautif, dont les lignes parlent aussi d'erreurs.
    trace = output.split("Error: script failed, expr:")[0]
    errors = [line.strip() for line in trace.splitlines() if "Error" in line]
    return errors[-1] if errors else "exit code %s" % code


def _write_unsaved_images(bpy, folder):
    """Écrit les pixels des images modifiées et non enregistrées, sans rien changer à ces images."""
    listing, total = [], 0
    for image in bpy.data.images:
        if not (image.is_dirty and image.has_data):
            continue
        width, height = image.size
        if total + width * height > _CAPTURE_UNSAVED_PIXELS:
            continue
        total += width * height
        values = array.array("f", bytes(4 * len(image.pixels)))
        image.pixels.foreach_get(values)
        with open(os.path.join(folder, "%d.pixels" % len(listing)), "wb") as handle:
            values.tofile(handle)
        listing.append([image.name, width, height])
    with open(os.path.join(folder, "images.json"), "w", encoding="utf-8") as handle:
        json.dump(listing, handle)


def _render_copy(binary, folder, scene_name, path):
    """Rend la copie de la scène écrite dans `folder`, puis retire ce dossier."""
    command = [
        binary,
        "--background",
        "--factory-startup",
        # Les scripts enfermés dans un fichier ne s'exécutent pas.
        "--disable-autoexec",
        os.path.join(folder, "scene.blend"),
        "--python-exit-code",
        "1",
        "--python-expr",
        _CAPTURE_SCRIPT,
        "--",
        scene_name,
        path,
        str(_CAPTURE_LONG_SIDE),
        str(_CAPTURE_SAMPLES),
    ]
    try:
        completed = subprocess.run(
            command,
            stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            timeout=_CAPTURE_TIMEOUT,
            # Sous Windows, sans quoi une console s'ouvre à chaque lecture de l'état.
            creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
        )
    except subprocess.TimeoutExpired:
        raise RuntimeError("the capture render took more than %d s" % _CAPTURE_TIMEOUT)
    finally:
        shutil.rmtree(folder, ignore_errors=True)
    if completed.returncode != 0 or not os.path.isfile(path):
        output = completed.stdout.decode("utf-8", "replace")
        raise RuntimeError(
            "the capture render failed: %s" % _reason(output, completed.returncode)
        )
    return True


ADAPTER = BlenderAdapter
