# fluidsynth.state.py — l'état du moteur `fluidsynth` : la partition du fichier MIDI, les instruments de la banque et le dernier rendu.
# Pourquoi : un modèle ne peut pas écouter : il lit ici les canaux, les notes et les instruments que la banque nomme, sous les limites d'un script, et reçoit du JSON.
import json
import os


def report(kind, message):
    line = json.dumps({"type": kind, "message": message, "traceback": ""})
    sys.stderr.write("\nLMM_ERROR: " + line + "\n")
    sys.stderr.flush()


def named(presets, channel, bank, program):
    """Un instrument de la partition avec le nom que la banque lui donne, ou rien quand elle ne l'a pas."""
    return {"bank": bank, "program": program, "instrument": preset_of(presets, channel, bank, program)}


def channels_of(song, presets):
    """Les canaux qui jouent : l'instrument du premier de leurs sons, le nombre de notes, les hauteurs extrêmes,
    et les autres instruments que le canal prend ensuite."""
    listed = {}
    for channel, pitch, _, _, _, bank, program in song["notes"]:
        entry = listed.setdefault(channel, {
            "channel": channel, **named(presets, channel, bank, program),
            "notes": 0, "lowest": pitch, "highest": pitch, "later": [],
        })
        entry["notes"] += 1
        entry["lowest"] = min(entry["lowest"], pitch)
        entry["highest"] = max(entry["highest"], pitch)
        if (bank, program) != (entry["bank"], entry["program"]) and not any(
            (other["bank"], other["program"]) == (bank, program) for other in entry["later"]
        ):
            entry["later"].append(named(presets, channel, bank, program))
    return [listed[channel] for channel in sorted(listed)]


def described_score(song, presets, work_dir):
    """Ce que le script a écrit, en temps (un temps est une noire) : le tempo, la fin de la dernière note, les
    canaux, les notes."""
    division = song["division"]
    tempos = song["tempos"]
    notes = [
        {"channel": channel, "pitch": pitch, "beat": round(begin / division, 4),
         "beats": round((end - begin) / division, 4), "velocity": velocity}
        for channel, pitch, begin, end, velocity, _, _ in song["notes"]
    ]
    state = {
        "tempo": round(60000000 / tempos[0][1], 3) if tempos else 120.0,
        "tempo_changes": [
            {"beat": round(tick / division, 4), "bpm": round(60000000 / microseconds, 3)} for tick, microseconds in tempos[1:]
        ],
        "beats": round(max((note[3] for note in song["notes"]), default=0) / division, 4),
        "channels": channels_of(song, presets),
    }
    if len(json.dumps(notes)) > NOTES_BUDGET:
        path = os.path.join(work_dir, "notes.json")
        with open(path, "w", encoding="utf-8") as out:
            json.dump(notes, out)
        state["notes_file"] = path
    else:
        state["notes"] = notes
    return state


def chosen_soundfont(work_dir, default_soundfont):
    """La banque du dernier rendu, sinon la banque par défaut."""
    try:
        with open(os.path.join(work_dir, "soundfont.json"), encoding="utf-8") as handle:
            kept = json.load(handle).get("soundfont")
    except (OSError, ValueError):
        kept = None
    return kept if isinstance(kept, str) and kept else default_soundfont


try:
    document = sys.argv[1]
    bound(*sys.argv[2:5])
    work_dir, default_soundfont = sys.argv[5:7]
except Exception as error:
    report("LimitError", "the process could not be prepared: %s" % error)
    sys.exit(3)
try:
    soundfont = chosen_soundfont(work_dir, default_soundfont)
    try:
        presets = soundfont_presets(soundfont)
        failure = None
    except ValueError as error:
        presets, failure = {}, str(error)
    empty = os.path.isfile(document) and os.path.getsize(document) == 0
    song = {"division": DIVISION, "tempos": [], "notes": [], "end_tick": 0} if empty else read_midi(document)
    state = {"soundfont": soundfont, "soundfont_error": failure}
    state.update(described_score(song, presets, work_dir))
    state["instruments"] = [
        {"bank": bank, "program": program, "name": name} for (bank, program), name in sorted(presets.items())
    ]
    shared = os.environ.get("LMM_SHARED_DIR")
    state["render"] = None
    if shared:
        try:
            state["render"] = last_render(os.path.join(shared, "fluidsynth.wav"), os.path.join(work_dir, "render.json"), document)
        except ValueError as error:
            state["render"] = {"error": str(error)}
except (RenderError, ValueError) as error:
    report("UnreadableDocument", str(error))
    sys.exit(1)
except Exception as error:
    report(type(error).__name__, str(error))
    sys.exit(1)
print(json.dumps(state))
