# Le moteur `lv2`, à la suite de `sound.measure.py` et de `media.page.py` : il ne fait que définir.
#
# L'hôte est le filtre `lv2` de FFmpeg. Il sort à zéro pour un réglage inconnu, hors bornes, qui n'est pas un
# nombre ou qui vise un port de sortie, et pour une entrée tronquée ou vide : le greffon et chaque réglage sont
# contrôlés contre ce que `lv2info` dit de ses ports avant de lancer, les niveaux des messages sont lus et le
# fichier est mesuré avant de prendre son nom.

# Ce que l'hôte de FFmpeg fournit : un greffon qui exige autre chose ne s'y charge pas.
HOST_FEATURES = (
    "http://lv2plug.in/ns/ext/urid#map",
    "http://lv2plug.in/ns/ext/urid#unmap",
    "http://lv2plug.in/ns/ext/buf-size#boundedBlockLength",
)
MOST_STEPS = 16
MOST_TAIL_S = 600
DEPTHS = {16: "pcm_s16le", 24: "pcm_s24le", 32: "pcm_s32le"}
# `lv2info` écrit les bornes avec six décimales : un écart plus petit que l'arrondi n'est pas un dépassement.
ROUNDING = 5e-7
FIXED_ARGUMENTS = ["-hide_banner", "-nostdin", "-nostats", "-loglevel", "level+warning", "-xerror", "-y"]
FAILING_LEVELS = ("[error]", "[fatal]", "[panic]")
SETTINGS_FILE = "plugins.json"
# La taille des données qu'un WAV écrit dans un tube annonce faute de la connaître.
UNKNOWN_SIZE = 0x7FFFF000
PLAIN = {"LC_ALL": "C"}


def lines_said(text, markers):
    import re

    lines = []
    for line in text.splitlines():
        if any(marker in line for marker in markers):
            line = re.sub(r" @ 0x[0-9a-f]+", "", line.strip())
            if line not in lines:
                lines.append(line)
    return lines[:MOST_WARNINGS]


def installed_uris():
    code, output, errors = launch([program_path(2)], "lv2ls", environment=PLAIN)
    if code != 0:
        raise RenderError("lv2ls ended with code %d: %s" % (code, tail(errors)))
    return [line.strip() for line in output.splitlines() if line.strip()]


def short_names(uris):
    """Le nom court de chaque URI, son dernier segment ; l'URI entière quand deux greffons le partagent."""
    import collections
    import re

    last = {uri: re.split(r"[/#:]", uri.rstrip("/#"))[-1] for uri in uris}
    count = collections.Counter(last.values())
    return {uri: name if count[name] == 1 else uri for uri, name in last.items()}


def number_or_none(text):
    import math

    try:
        value = float(text)
    except (TypeError, ValueError):
        return None
    return value if math.isfinite(value) else None


def read_port(block):
    """Un port tel que `lv2info` l'écrit : ses types, ses propriétés, ses points d'échelle, ses bornes."""
    import re

    fields, key = {}, None
    for line in block.splitlines():
        found = re.match(r"\t\t([A-Z][A-Za-z ]*):\s*(.*)$", line)
        if found:
            key = found.group(1)
            fields[key] = [found.group(2).strip()] if found.group(2).strip() else []
        elif key and line.startswith(("\t\t ", "\t\t\t")) and line.strip():
            fields[key].append(line.strip())
    first = {name: values[0] for name, values in fields.items() if values}
    choices = {}
    for line in fields.get("Scale Points", []):
        found = re.match(r'(\S+) = "(.*)"$', line)
        if found and number_or_none(found.group(1)) is not None:
            choices[number_or_none(found.group(1))] = found.group(2)
    return {
        "types": {value.rsplit("#", 1)[-1] for value in fields.get("Type", [])},
        "properties": {value.rsplit("#", 1)[-1] for value in fields.get("Properties", [])},
        "symbol": first.get("Symbol"),
        "group": first.get("Group"),
        "name": first.get("Name"),
        "min": number_or_none(first.get("Minimum")),
        "max": number_or_none(first.get("Maximum")),
        "default": number_or_none(first.get("Default")),
        "choices": choices,
    }


def plain_number(value):
    return int(value) if value is not None and value == int(value) else value


def setting_of(port):
    entry = {"symbol": port["symbol"], "name": port["name"]}
    kind = "number"
    if "toggled" in port["properties"]:
        kind = "toggle"
    elif "enumeration" in port["properties"] and port["choices"]:
        kind = "choice"
    elif "integer" in port["properties"]:
        kind = "integer"
    entry["type"] = kind
    for key in ("default", "min", "max"):
        entry[key] = plain_number(port[key])
    if port["choices"]:
        entry["choices"] = {str(plain_number(value)): label for value, label in sorted(port["choices"].items())}
    return entry


def other_signal(inputs):
    """Deux entrées audio ne sont les deux canaux d'un son que si aucune n'est une chaîne latérale et qu'elles
    sont du même groupe : l'hôte y mettrait sinon le canal droit sans le dire."""
    for port in inputs:
        symbol = (port["symbol"] or "").lower()
        if "isSideChain" in port["properties"] or symbol == "sc" or "sidechain" in symbol:
            return True
    return len({port["group"] for port in inputs if port["group"]}) > 1


def plugin_info(uri):
    """Le greffon `uri` : nom, canaux audio, réglages, et la raison pour laquelle il ne s'emploie pas."""
    import re

    code, output, errors = launch([program_path(3), uri], "lv2info", environment=PLAIN)
    if code != 0:
        raise RenderError("lv2info cannot read %s: %s" % (uri, tail(output + errors)))
    parts = re.split(r"\n\tPort \d+:\n", output)
    head = parts[0]
    name = re.search(r"^\tName:\s*(.*)$", head, re.M)
    required = re.search(r"^\tRequired Features:(.*(?:\n\t .*)*)", head, re.M)
    heard = []
    outputs = 0
    settings = []
    for block in parts[1:]:
        port = read_port(block)
        if "AudioPort" in port["types"]:
            if "InputPort" in port["types"]:
                heard.append(port)
            outputs += "OutputPort" in port["types"]
        elif "ControlPort" in port["types"] and "InputPort" in port["types"] and port["symbol"]:
            settings.append(setting_of(port))
    missing = [f for f in (required.group(1).split() if required else []) if f not in HOST_FEATURES]
    inputs = len(heard)
    reason = None
    if inputs not in (1, 2) or outputs not in (1, 2):
        reason = ("it has %d audio inputs and %d audio outputs: an effect here has one or two of each (no "
                  "instrument, side chain or mixer)" % (inputs, outputs))
    elif inputs == 2 and other_signal(heard):
        reason = "its second audio input is a side chain or another signal, not the second channel"
    elif missing:
        reason = "it requires %s, which the host does not give" % ", ".join(missing)
    return {
        "uri": uri,
        "name": name.group(1).strip() if name else uri,
        "inputs": inputs,
        "outputs": outputs,
        "latency": bool(re.search(r"^\tHas latency:\s*yes", head, re.M)),
        "settings": settings,
        "unusable": reason,
    }


def find_plugin(wanted, uris, names):
    import difflib

    if not isinstance(wanted, str) or not wanted:
        raise ValueError("a plugin is its short name or its URI, not %r" % (wanted,))
    if wanted in names:
        uri = wanted
    else:
        uri = next((uri for uri in uris if names[uri] == wanted), None)
    if uri is None:
        close = difflib.get_close_matches(wanted, list(names.values()), 5, 0.4)
        raise ValueError("there is no plugin %r%s; plugins() lists them" % (
            wanted, ": did you mean %s" % ", ".join(close) if close else ""))
    info = plugin_info(uri)
    info["id"] = names[uri]
    if info["unusable"]:
        raise ValueError("the plugin %s cannot be used: %s" % (info["id"], info["unusable"]))
    return info


def catalogue():
    """Tous les greffons utilisables, avec leurs réglages."""
    uris = installed_uris()
    names = short_names(uris)
    found = []
    for uri in uris:
        try:
            info = plugin_info(uri)
        except RenderError:
            continue
        if not info.pop("unusable"):
            info["id"] = names[uri]
            found.append(info)
    return found


def summary(info):
    return {"id": info["id"], "uri": info["uri"], "name": info["name"], "inputs": info["inputs"],
            "outputs": info["outputs"], "settings": len(info["settings"])}


def plugins(text=None):
    """The usable plugins: `id`, `uri`, `name`, audio `inputs` and `outputs`, and how many `settings`. `text`
    keeps those whose id or name holds it, whatever the case."""
    wanted = (text or "").lower()
    return [summary(info) for info in catalogue()
            if wanted in info["id"].lower() or wanted in info["name"].lower()]


def settings(plugin):
    """One plugin and every setting it takes: `symbol`, `name`, `type` (number, integer, toggle or choice),
    `default`, `min`, `max` and, when the plugin names values, `choices`."""
    uris = installed_uris()
    info = find_plugin(plugin, uris, short_names(uris))
    del info["unusable"]
    return info


def checked_value(plugin, setting, value):
    """La valeur à donner à l'hôte, ou le refus qui nomme le greffon, le réglage et ce qu'il accepte."""
    import math

    label = "%s of %s" % (setting["symbol"], plugin)
    choices = setting.get("choices", {})
    if setting["type"] == "toggle" and isinstance(value, bool):
        return int(value)
    if isinstance(value, str):
        for number, name in choices.items():
            if name == value:
                return float(number)
        raise ValueError("%s takes a number%s, not %r" % (
            label, " or one of the names %s" % ", ".join(map(repr, choices.values())) if choices else "", value))
    if isinstance(value, bool) or not isinstance(value, (int, float)) or not math.isfinite(value):
        raise ValueError("%s takes a finite number, not %r" % (label, value))
    if setting["type"] == "toggle" and value not in (0, 1):
        raise ValueError("%s is a switch: True, False, 0 or 1, not %r" % (label, value))
    low, high = setting["min"], setting["max"]
    if (low is not None and value < low - ROUNDING) or (high is not None and value > high + ROUNDING):
        raise ValueError("%s goes from %s to %s, not %r" % (label, low, high, value))
    if setting["type"] == "integer" and value != int(value):
        raise ValueError("%s takes a whole number, not %r" % (label, value))
    if setting["type"] == "choice" and not any(abs(float(number) - value) <= ROUNDING for number in choices):
        raise ValueError("%s takes one of %s, not %r" % (
            label, ", ".join("%s (%s)" % item for item in choices.items()), value))
    return value


def checked_chain(chain):
    """Chaque étape, greffon et réglages, contrôlée avant que rien ne soit lancé."""
    import difflib

    if not isinstance(chain, (list, tuple)) or not chain:
        raise ValueError('chain is a list of steps, such as ["Reverb", ("Compressor", {"ratio": 4})]')
    if len(chain) > MOST_STEPS:
        raise ValueError("a chain has at most %d steps" % MOST_STEPS)
    uris = installed_uris()
    names = short_names(uris)
    steps = []
    for step in chain:
        if isinstance(step, str):
            wanted, given = step, {}
        elif isinstance(step, (list, tuple)) and len(step) == 2 and isinstance(step[1], dict):
            wanted, given = step
        else:
            raise ValueError("a step is a plugin or a pair (plugin, {symbol: value}), not %r" % (step,))
        info = find_plugin(wanted, uris, names)
        known = {setting["symbol"]: setting for setting in info["settings"]}
        values = {}
        for symbol, value in given.items():
            if symbol not in known:
                close = difflib.get_close_matches(str(symbol), list(known), 5, 0.4)
                raise ValueError("%s has no setting %r%s; settings(%r) lists them" % (
                    info["id"], symbol, ": did you mean %s" % ", ".join(close) if close else "", info["id"]))
            values[symbol] = checked_value(info["id"], known[symbol], value)
        steps.append((info, values))
    return steps


def escaped(text):
    """Les deux niveaux de citation d'une description de filtres : l'option, puis le graphe."""
    for specials in ("\\':", "\\'[],;"):
        text = "".join("\\" + c if c in specials else c for c in text)
    return text


def filter_graph(steps, channels, pad):
    """Le graphe des filtres et ce qu'il dit des canaux : l'hôte les convertirait sans le dire."""
    parts, warnings = [], []
    if pad:
        parts.append("apad=pad_dur=%r" % float(pad))
    for info, values in steps:
        if channels == 1 and info["inputs"] == 2:
            parts.append("pan=stereo|c0=c0|c1=c0")
            warnings.append("%s takes two channels: the single one was copied on both" % info["id"])
        elif channels == 2 and info["inputs"] == 1:
            parts.append("pan=mono|c0=0.5*c0+0.5*c1")
            warnings.append("%s takes one channel: the two were averaged" % info["id"])
        text = "lv2=p=" + escaped(info["uri"])
        if values:
            text += ":c=" + "|".join("%s=%r" % (symbol, float(value)) for symbol, value in values.items())
        parts.append(text)
        channels = info["outputs"]
    return ",".join(parts), warnings


def audio_stream(path):
    import json

    code, output, errors = launch(
        [program_path(1), "-v", "error", "-of", "json", "-select_streams", "a:0",
         "-show_entries", "stream=codec_name,channels:format=format_name,duration", path],
        "ffprobe", environment=PLAIN)
    if code != 0:
        raise RenderError("ffprobe cannot read %s: %s" % (path, tail(errors)))
    try:
        read = json.loads(output)
        if not read["streams"]:
            raise RenderError("%s holds no sound" % path)
        stream = read["streams"][0]
        container = read["format"]
        return (stream["codec_name"], int(stream["channels"]), container["format_name"],
                number_or_none(container.get("duration")))
    except (ValueError, KeyError, TypeError) as error:
        raise RenderError("ffprobe gave no readable answer for %s: %s" % (path, error)) from None


def missing_wav_bytes(path):
    """Les octets que l'en-tête d'un WAV annonce et que le fichier n'a pas : coupé entre deux paquets, il se lit
    sans une erreur."""
    import os

    with open(path, "rb") as handle:
        if handle.read(12)[:4] != b"RIFF":
            return 0
        while True:
            head = handle.read(8)
            if len(head) < 8:
                return 0
            size = int.from_bytes(head[4:], "little")
            if head[:4] == b"data":
                return 0 if size >= UNKNOWN_SIZE else max(0, size - (os.path.getsize(path) - handle.tell()))
            handle.seek(size + (size & 1), 1)


def run_ffmpeg(arguments, shown, timeout=None):
    """Lance FFmpeg ; une erreur annoncée compte même au code zéro (une entrée tronquée)."""
    code, _, errors = launch(
        [program_path(0)] + FIXED_ARGUMENTS + arguments, "ffmpeg", timeout, environment=PLAIN)
    if code != 0:
        raise RenderError("ffmpeg ended with code %d on %s: %s" % (code, shown, tail(errors)))
    failures = lines_said(errors, FAILING_LEVELS)
    if failures:
        raise RenderError("ffmpeg ended with code 0 but reported on %s: %s" % (shown, " | ".join(failures)))
    if "Unknown option" in errors:
        raise RenderError("the host ignored a setting: %s" % tail(errors))
    return errors


def measured_sound(path):
    """La mesure commune du son : un format qu'elle ne lit pas vite est d'abord décodé en PCM 32 bits."""
    import os

    path = os.path.abspath(os.fspath(path))
    if not os.path.isfile(path):
        raise RenderError("%s is not a file" % path)
    codec, _, container, declared = audio_stream(path)
    missing = missing_wav_bytes(path) if container == "wav" else 0
    if missing:
        raise RenderError("%s is truncated: its header announces %d bytes of sound that it does not hold"
                          % (path, missing))
    result = None
    if container == "wav" and codec in ("pcm_s16le", "pcm_s32le"):
        try:
            result = measure(path)
        except ValueError:
            pass
    if result is None:
        decoded = os.path.join(os.environ["LMM_WORK_DIR"], HIDDEN + "measure.wav")
        remove_if_there(decoded)
        try:
            run_ffmpeg(["-i", path, "-map", "0:a:0", "-c:a", "pcm_s32le", "-f", "wav", decoded], path)
            try:
                result = measure(decoded)
            except ValueError as error:
                raise RenderError(str(error)) from None
        finally:
            remove_if_there(decoded)
    # FLAC dit sa durée dans son en-tête ; les formats avec perte ne la disent pas assez juste.
    if container == "flac" and declared and result["duration_s"] < declared - 0.05:
        raise RenderError("%s is truncated: %s s announced, %s s read" % (path, declared, result["duration_s"]))
    bits = {"pcm_s16le": 16, "pcm_s24le": 24, "pcm_s32le": 32}.get(codec)
    result.update(path=path, format=container, bits=bits, size_bytes=os.path.getsize(path))
    return result


def measure_file(path):
    """What a sound file holds: `format`, `duration_s`, `sample_rate`, `bits` and, for each channel,
    `peak_dbfs`, `rms_dbfs` (null for silence) and `full_scale_samples`."""
    return measured_sound(path)


def silent(measured):
    return all(channel["rms_dbfs"] is None for channel in measured["channels"])


def effects(source, chain, output, tail=0, bits=24, timeout=None):
    """Passes the sound file `source` through the plugins of `chain`, in order, and writes `output`, a WAV; relative
    names are taken in the exchange directory. A step is a plugin or a pair (plugin, {symbol: value}). `tail` adds
    that many seconds of silence before the effects, for a reverb or a delay to ring. Returns the measure of the file
    with `source` (the measure of the input), `chain` and `warnings`."""
    import math
    import os

    if not isinstance(source, (str, os.PathLike)) or not os.fspath(source):
        raise ValueError("source is the name of a sound file, not %r" % (source,))
    source = os.path.abspath(os.path.join(shared(), os.fspath(source)))
    path = output_path(output)
    if not path.lower().endswith(".wav"):
        raise ValueError("output %r is a .wav file: another format is made from it with sox or ffmpeg" % output)
    if bits not in DEPTHS:
        raise ValueError("bits is 16, 24 or 32, not %r" % (bits,))
    if isinstance(tail, bool) or not isinstance(tail, (int, float)) or not 0 <= tail <= MOST_TAIL_S:
        raise ValueError("tail is a number of seconds from 0 to %d, not %r" % (MOST_TAIL_S, tail))
    steps = checked_chain(chain)
    if not os.path.isfile(source):
        raise RenderError("the source %s is not a file" % source)
    channels = audio_stream(source)[1]
    if channels not in (1, 2):
        raise RenderError("%s has %d channels: an effect takes one or two" % (source, channels))
    before = measured_sound(source)
    if not before["duration_s"]:
        raise RenderError("%s holds no sound sample" % source)
    graph, warnings = filter_graph(steps, channels, tail)
    temporary = hidden_path(path)
    remove_if_there(temporary)
    try:
        errors = run_ffmpeg(
            ["-i", source, "-map", "0:a:0", "-af", graph, "-c:a", DEPTHS[bits], "-f", "wav", temporary],
            source, timeout)
        if not os.path.isfile(temporary):
            raise RenderError("ffmpeg wrote no file: %s" % errors.strip()[-OUTPUT_TAIL:])
        measured = measured_sound(temporary)
        if not measured["duration_s"]:
            raise RenderError("the effects gave a file with no sound sample")
        wanted = before["duration_s"] + tail
        if abs(measured["duration_s"] - wanted) > 0.05:
            raise RenderError("%s s of sound expected, %s s produced" % (round(wanted, 3), measured["duration_s"]))
        used = [{"id": info["id"], "uri": info["uri"],
                 "set": {symbol: plain_number(value) for symbol, value in values.items()}}
                for info, values in steps]
        publish(temporary, path, {"source": before, "chain": used})
    finally:
        remove_if_there(temporary)
    if silent(measured) and not silent(before):
        warnings.append("the output is silent while the source is not")
    if any(channel["full_scale_samples"] for channel in measured["channels"]):
        warnings.append("samples reach full scale: lower a level before the end of the chain")
    measured.update(path=path, source=before, chain=used, warnings=warnings)
    return measured


def measure_output(path):
    return measured_sound(path)


def chain_state(record):
    """La dernière chaîne, chaque réglage avec la valeur qu'il avait : celle du script, sinon son défaut."""
    steps = []
    for step in record:
        try:
            info = plugin_info(step["uri"])
        except RenderError as error:
            steps.append(dict(step, error=str(error)))
            continue
        for setting in info["settings"]:
            setting["value"] = step["set"].get(setting["symbol"], setting["default"])
        steps.append({"id": step["id"], "uri": step["uri"], "name": info["name"], "settings": info["settings"]})
    return steps


def more_state(state, work_dir):
    """Les greffons utilisables, leurs réglages dans un fichier, et la dernière chaîne avec sa source."""
    import json
    import os

    found = catalogue()
    path = os.path.join(work_dir, SETTINGS_FILE)
    with open(path + ".new", "w", encoding="utf-8") as out:
        json.dump({info["id"]: info for info in found}, out)
    os.replace(path + ".new", path)
    state["plugins"] = [summary(info) for info in found]
    state["settings_file"] = path
    try:
        with open(os.path.join(work_dir, RECORD), encoding="utf-8") as handle:
            record = json.load(handle)
        state["source"], state["chain"] = record["source"], chain_state(record["chain"])
    except (OSError, ValueError, KeyError, TypeError):
        state["source"], state["chain"] = None, None


def provided_names():
    return {"effects": effects, "plugins": plugins, "settings": settings, "measure": measure_file,
            "shared": shared, "RenderError": RenderError}
