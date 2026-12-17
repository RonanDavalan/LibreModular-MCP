# Le moteur `solidcraft`, à la suite de `media.page.py` : il ne fait que définir.
#
# `solidcraft-cli run` accepte sans rien dire une clé inconnue et écrit là où le script le demande : les étapes
# sont contrôlées contre leur contrat (`--param-check strict`), le bac borne les écritures. Les sorties sont
# écrites dans un dossier caché voisin puis renommées : le nom d'un fichier est inscrit dans un STEP et un STL.

FORMATS = (".step", ".stp", ".stl", ".3mf", ".obj", ".iges", ".igs", ".gltf", ".glb")
RECORD_DESIGN = "design.json"
# Ce que la mesure d'un solide rend au script ; le reste de la réponse de SolidCraft est interne.
MEASURED = ("name", "bbox", "volume_mm3", "area_mm2", "mass_g", "faces", "closed", "notes")


def program_said(errors):
    """Les avertissements du dessin par le processeur disent ce que le bac impose : ils ne sont pas répétés."""
    return "\n".join(line for line in errors.splitlines() if "CPU rasterizer" not in line)


def solidcraft(*arguments, timeout=None):
    """Runs `solidcraft-cli` with these words (`"commands", "extrude"`) and returns what it printed. A relative
    path is taken in the work directory: use `shared(name)`. Raises RenderError when it ends with an error."""
    words = command_line(arguments)
    code, output, errors = launch([program_path(0)] + words, "solidcraft-cli", timeout)
    if code != 0:
        raise RenderError("solidcraft-cli ended with code %d: %s" % (code, tail(program_said(errors) or output)))
    return output


def parsed(text, what):
    import json

    try:
        return json.loads(text)
    except ValueError:
        raise RenderError("solidcraft-cli gave no %s: %s" % (what, tail(text))) from None


def commands(text=""):
    """The commands whose id contains `text`: `id`, `label` and `params`. Without `text`, the ids only."""
    listed = parsed(solidcraft("commands", *([text] if text else [])), "list of commands")
    if not text:
        return [command["id"] for command in listed]
    return [{key: command.get(key) for key in ("id", "label", "params")} for command in listed]


def describe(command_id):
    """The documentation of one command and its input and output JSON Schemas."""
    return parsed(solidcraft("commands", "--id", command_id), "description")


def skill(name="solidcraft-modeling", file=None):
    """A guide for agents shipped with SolidCraft. `skill(file="reference.md")` gives the shapes of the usual
    commands and a worked example."""
    return solidcraft("skill", name, *([file] if file else []))


def steps_of(steps):
    """Les étapes du script, en objets de SolidCraft : `("solid.box", {...})` ou `{"command": ..., "params": ...}`."""
    if isinstance(steps, dict):
        steps = steps.get("commands", steps)
    if not isinstance(steps, (list, tuple)):
        raise ValueError("steps is a list of (command, params), not %r" % (steps,))
    made = []
    for step in steps:
        if isinstance(step, str):
            step = (step, {})
        if isinstance(step, (list, tuple)) and len(step) == 2:
            step = {"command": step[0], "params": step[1]}
        if not isinstance(step, dict) or not isinstance(step.get("command"), str):
            raise ValueError("a step is (command, params) or {'command': ..., 'params': ...}, not %r" % (step,))
        made.append({"command": step["command"], "params": step.get("params") or {}})
    return made


def design_path(design):
    """Un document ou un solide à reprendre : un nom relatif est pris dans le répertoire d'échange."""
    import os

    if not isinstance(design, (str, os.PathLike)):
        raise ValueError("a design is the path of a file, not %r" % (design,))
    path = os.path.abspath(os.path.join(shared(), os.fspath(design)))
    if not os.path.isfile(path):
        raise RenderError("%s does not exist" % path)
    return path


def measured(body):
    return {key: body[key] for key in MEASURED if key in body and body[key] not in ([], None)}


def build(steps=(), *, design=None, save=None, out=(), params=None, timeout=None):
    """Runs the commands `steps` on an empty design, or on `design` (a .sc or .step file), then writes `save`
    (.sc) and each file of `out` (step, stl, 3mf, obj, iges, gltf). `params` sets existing parameters of
    `design`. Returns `bodies` (bbox in mm, volume, area, mass, faces, closed), `total`, `results` (one per
    step), `files` and `warnings`. RenderError with the step and the reason when a step or a feature fails:
    nothing is written then."""
    import json
    import os
    import tempfile

    work = os.environ["LMM_WORK_DIR"]
    wanted = [out] if isinstance(out, (str, os.PathLike)) else list(out)
    targets = [output_path(name) for name in wanted]
    for path in targets:
        if os.path.splitext(path)[1].lower() not in FORMATS:
            raise ValueError("out is one of %s, not %s" % (", ".join(FORMATS), path))
    if save is not None:
        saved = output_path(save)
        if os.path.splitext(saved)[1].lower() != ".sc":
            raise ValueError("save is a .sc design, not %s" % saved)
        targets.append(saved)
    if len(set(targets)) != len(targets):
        raise ValueError("two outputs have the same name")
    made = steps_of(steps)
    if not made and design is None:
        raise ValueError("give steps, a design or both")
    source = None if design is None else design_path(design)
    if params and source is None:
        raise ValueError("params sets the parameters of an existing design: give design=")
    holders = {}
    with tempfile.TemporaryDirectory(dir=work) as scratch:
        try:
            for path in targets:
                directory = os.path.dirname(path)
                if directory not in holders:
                    holders[directory] = tempfile.mkdtemp(prefix=HIDDEN, dir=directory)
            hidden = [os.path.join(holders[os.path.dirname(path)], os.path.basename(path)) for path in targets]
            # La mesure relit le document : sans `save`, il est écrit dans le dossier jetable.
            kept = hidden[-1] if save is not None else os.path.join(scratch, "design.sc")
            script = os.path.join(scratch, "script.json")
            with open(script, "w", encoding="utf-8") as handle:
                json.dump({"commands": made}, handle)
            results = os.path.join(scratch, "results.json")
            words = [program_path(0), "run", script, "--param-check", "strict", "--results", "--json-out", results,
                     "--save", kept]
            if source is not None:
                words += ["--in", source]
            for name, value in (params or {}).items():
                words += ["--param", "%s=%s" % (name, value)]
            for path in hidden:
                if path != kept:
                    words += ["--out", path]
            code, said, errors = launch(words, "solidcraft-cli", timeout)
            if code != 0 or not os.path.isfile(kept):
                raise RenderError("solidcraft-cli gave no design: %s" % tail(program_said(errors) or said))
            with open(results, encoding="utf-8") as handle:
                answers = json.load(handle)
            report = parsed(solidcraft("eval", kept, timeout=timeout), "measure")
            warnings = []
            for rank, answer in enumerate(answers, 1):
                if not isinstance(answer, dict):
                    continue
                if answer.get("warning"):
                    warnings.append("step %d: %s" % (rank, answer["warning"]))
                touched = [answer.get(key) for key in ("created_bodies", "changed_bodies", "removed_bodies")]
                if touched == [[], [], []]:
                    warnings.append("step %d (%s) changed no body" % (rank, made[rank - 1]["command"]))
            bodies = [measured(body) for body in report.get("bodies", [])]
            warnings += ["%s is not a closed solid" % body.get("name") for body in bodies
                         if body.get("closed") is False]
            for temporary, path in zip(hidden, targets):
                if not os.path.isfile(temporary):
                    raise RenderError("solidcraft-cli did not write %s" % path)
            answer = {
                "bodies": bodies, "total": report.get("total", {}), "results": answers,
                "files": targets, "warnings": warnings[:MOST_WARNINGS],
            }
            with open(os.path.join(work, RECORD_DESIGN), "w", encoding="utf-8") as handle:
                json.dump({key: answer[key] for key in ("bodies", "total", "files", "warnings")}, handle)
            for temporary, path in zip(hidden, targets):
                publish(temporary, path)
            return answer
        finally:
            for holder in holders.values():
                for name in os.listdir(holder):
                    remove_if_there(os.path.join(holder, name))
                os.rmdir(holder)


def snapshot(design, output="view.png", *, view="iso", width=1600, height=1200, section=None, timeout=None):
    """Draws a design (.sc, or .step) as a PNG. `view`: iso, front, back, top, bottom, left, right. `section="z=3"`
    cuts the model to show its inside. Returns `path`, `width`, `height`. Look at the image."""
    import os

    source = design_path(design)
    path = output_path(output)
    if os.path.splitext(path)[1].lower() != ".png":
        raise ValueError("a snapshot is a .png file, not %s" % path)
    for name, value in (("width", width), ("height", height)):
        if type(value) is not int or not 64 <= value <= 4096:
            raise ValueError("%s is a whole number of pixels from 64 to 4096, not %r" % (name, value))
    temporary = hidden_path(path)
    remove_if_there(temporary)
    try:
        words = ["snapshot", source, "--out", temporary, "--view", view,
                 "--width", str(width), "--height", str(height)]
        if section is not None:
            words += ["--section", section]
        solidcraft(*words, timeout=timeout)
        if not os.path.isfile(temporary):
            raise RenderError("solidcraft-cli drew no image of %s" % source)
        publish(temporary, path, {"design": source})
    finally:
        remove_if_there(temporary)
    return measure_output(path)


def measure_output(path):
    """La mesure du dernier fichier produit : les dimensions d'une image, la taille d'un autre fichier."""
    import os

    size = os.path.getsize(path)
    if not path.lower().endswith(".png"):
        return {"path": path, "size_bytes": size}
    with open(path, "rb") as handle:
        head = handle.read(24)
    if len(head) != 24 or head[:8] != b"\x89PNG\r\n\x1a\n":
        raise RenderError("%s is not a PNG image" % path)
    return {
        "path": path, "width": int.from_bytes(head[16:20], "big"), "height": int.from_bytes(head[20:24], "big"),
        "size_bytes": size,
    }


def more_state(state, work_dir):
    """Le dernier dessin construit, à côté du dernier fichier produit."""
    import json
    import os

    try:
        with open(os.path.join(work_dir, RECORD_DESIGN), encoding="utf-8") as handle:
            state["design"] = json.load(handle)
    except (FileNotFoundError, ValueError):
        state["design"] = None


def provided_names():
    """The names the script of the model receives."""
    return {
        "solidcraft": solidcraft, "commands": commands, "describe": describe, "skill": skill, "build": build,
        "snapshot": snapshot, "shared": shared, "RenderError": RenderError,
    }
