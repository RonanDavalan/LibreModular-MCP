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
# Cycles sur le processeur : pas de shaders à compiler au premier rendu (EEVEE en mettait 29 s), et
# aucun écran nécessaire. Une scène en Workbench garde son moteur, qui lit d'autres couleurs.
_CAPTURE_SCRIPT = """
import array, bpy, json, os, sys
name, target, long_side, samples = sys.argv[sys.argv.index("--") + 1:]
scene = bpy.data.scenes[name]
folder = os.path.dirname(bpy.data.filepath)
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
render = scene.render
if render.engine != "BLENDER_WORKBENCH":
    render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = int(samples)
    scene.cycles.use_denoising = False
width = render.resolution_x * render.resolution_percentage / 100
height = render.resolution_y * render.resolution_percentage / 100
ratio = min(1.0, int(long_side) / max(width, height))
render.resolution_x = max(4, round(width * ratio))
render.resolution_y = max(4, round(height * ratio))
render.resolution_percentage = 100
# Les nœuds de sortie de fichier du compositeur écriraient chez l'utilisateur.
render.use_compositing = False
render.use_sequencer = False
render.use_border = False
render.use_multiview = False
render.use_file_extension = False
render.image_settings.file_format = "PNG"
render.filepath = target
bpy.ops.render.render(write_still=True, scene=name)
"""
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
        return {"bpy": bpy} if bpy is not None else {}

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
        if scene is None:
            return {
                "scene": None,
                "objects": [],
                "selected_objects": [],
                "frame_range": None,
                "render_engine": None,
            }
        items = list(scene.objects)
        return {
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
        # Ce que l'utilisateur voit d'un objet en mode édition n'est pas encore dans son maillage.
        for item in scene.objects:
            if getattr(item, "mode", None) == "EDIT":
                item.update_from_editmode()
        folder = tempfile.mkdtemp(prefix="blender-capture-", dir=os.path.dirname(path))
        try:
            _write_unsaved_images(bpy, folder)
            bpy.data.libraries.write(
                os.path.join(folder, "scene.blend"), {scene}, path_remap="ABSOLUTE"
            )
        except BaseException:
            shutil.rmtree(folder, ignore_errors=True)
            raise
        return functools.partial(_render_copy, bpy.app.binary_path, folder, scene.name, path)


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
        lines = completed.stdout.decode("utf-8", "replace").splitlines()
        errors = [line for line in lines if "Error" in line]
        raise RuntimeError(
            "the capture render failed: %s"
            % (errors[-1].strip() if errors else "exit code %s" % completed.returncode)
        )
    return True


ADAPTER = BlenderAdapter
