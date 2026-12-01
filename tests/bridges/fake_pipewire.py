"""Un faux PipeWire pour les tests du pont de JACK : deux programmes qui lisent et changent un graphe
écrit dans un répertoire à eux, et ce graphe, avec les propriétés qu'un vrai serveur porte et que l'état
ne doit jamais rendre.

Pourquoi ce module existe
Le pont lance `pw-link` et `pw-dump` : pour que le verdict ne dépende ni de la machine ni d'un serveur de son,
les tests lui donnent des programmes qui jouent le même rôle sur un fichier. Ces programmes sont ceux de
tests/fixtures/pipewire/, que les tests de Rust copient aussi.
"""

import json
import os
import pathlib
import shutil

ROOT = pathlib.Path(__file__).resolve().parents[2]
FIXTURES = ROOT / "tests" / "fixtures" / "pipewire"

# Des valeurs qu'un état de pont ne doit jamais contenir : elles viennent des clients du serveur.
SECRET_USER = "alice-secret-account"
SECRET_HOST = "secret-machine-name"
SECRET_TITLE = "Confidential contract draft.odt"


def _node(identifier, name, **extra):
    props = {
        "node.name": name,
        "media.class": "Audio/Sink",
        "media.name": SECRET_TITLE,
        "application.process.user": SECRET_USER,
        "application.process.host": SECRET_HOST,
    }
    props.update(extra)
    return {"id": identifier, "type": "PipeWire:Interface:Node", "info": {"props": props}}


def _port(identifier, node, name, direction, dsp, **extra):
    props = {"node.id": node, "port.name": name, "port.direction": direction}
    if dsp is not None:
        props["format.dsp"] = dsp
    props.update(extra)
    return {"id": identifier, "type": "PipeWire:Interface:Port", "info": {"props": props}}


def _link(identifier, output, input_):
    return {
        "id": identifier,
        "type": "PipeWire:Interface:Link",
        "info": {"props": {"link.output.port": output, "link.input.port": input_}, "state": "active"},
    }


AUDIO = "32 bit float mono audio"


def graph():
    """Un graphe : un métronome, un retard, une carte son (ports physiques), un port MIDI à l'ancien format et
    un autre au nouveau, un port vidéo, un port sans format, une liaison métronome vers retard, une liaison
    vers un port qui n'existe pas, un port d'un nœud sans nom et un port sans nom."""
    return [
        {"id": 0, "type": "PipeWire:Interface:Core", "info": {"props": {"core.name": "pipewire-0"}}},
        {
            "id": 1,
            "type": "PipeWire:Interface:Client",
            "info": {"props": {"application.process.user": SECRET_USER, "application.process.host": SECRET_HOST}},
        },
        _node(10, "metro"),
        _node(11, "jack_delay"),
        _node(12, "alsa_output.card", **{"node.nick": SECRET_TITLE}),
        _node(13, "Midi-Bridge"),
        _node(14, "camera"),
        {"id": 15, "type": "PipeWire:Interface:Node", "info": {"props": {"media.class": "Audio/Source"}}},
        _port(20, 10, "120_bpm", "out", AUDIO),
        _port(21, 11, "in", "in", AUDIO),
        _port(22, 11, "out", "out", AUDIO),
        _port(23, 12, "playback_FL", "in", AUDIO, **{"port.physical": True, "port.terminal": True}),
        _port(24, 12, "monitor_FL", "out", AUDIO, **{"port.monitor": True}),
        _port(25, 13, "Through (capture)", "out", "8 bit raw midi", **{"port.physical": True}),
        _port(26, 13, "Through (playback)", "in", "32 bit raw UMP", **{"port.physical": True}),
        _port(27, 14, "video_out", "out", "32 bit float RGBA video"),
        _port(28, 14, "raw", "out", None),
        _port(29, 15, "capture", "out", AUDIO),
        {"id": 30, "type": "PipeWire:Interface:Port", "info": {"props": {"node.id": 10, "port.direction": "out"}}},
        _link(40, 20, 21),
        _link(41, 20, 999),
    ]


def install(directory, objects=None):
    """Copie les deux programmes dans `directory` (mode 700), y écrit le graphe et rend les deux chemins."""
    directory = pathlib.Path(directory)
    for name in ("pw-link", "pw-dump"):
        target = directory / name
        shutil.copyfile(FIXTURES / name, target)
        os.chmod(target, 0o700)
    write_graph(directory, graph() if objects is None else objects)
    return str(directory / "pw-link"), str(directory / "pw-dump")


def write_graph(directory, objects):
    with open(pathlib.Path(directory) / "graph.json", "w", encoding="utf-8") as handle:
        json.dump(objects, handle)


def read_graph(directory):
    with open(pathlib.Path(directory) / "graph.json", encoding="utf-8") as handle:
        return json.load(handle)


def calls(directory):
    """Les appels que les deux programmes ont reçus, dans l'ordre."""
    path = pathlib.Path(directory) / "calls.jsonl"
    if not path.exists():
        return []
    return [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines() if line]
