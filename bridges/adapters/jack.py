"""Adaptateur JACK servi par PipeWire : lister, relier et délier des ports avec `pw-link` et `pw-dump`.

Pourquoi ce module existe
Relier des ports demande le serveur de son de l'opérateur, qui tourne avec ses droits : le bac des moteurs
n'en reçoit aucune porte. Ce pont est un processus autonome qui lance lui-même les deux programmes du système
et ne donne à un script que quatre gestes, jamais le serveur ni un programme. Ce fichier est le seul endroit
qui les connaît, pour que le cœur reste le même pour toutes les applications.
"""

import json
import os
import selectors
import subprocess
import time

DEFAULT_PORT = 9305

# Les seuls programmes que cet adaptateur lance : des chemins fixes, jamais une valeur du script ni de
# l'environnement.
PW_LINK = "/usr/bin/pw-link"
PW_DUMP = "/usr/bin/pw-dump"

# Combien de temps un programme a pour répondre, la version à part : elle est demandée au démarrage du pont.
CALL_TIMEOUT_S = 10.0
VERSION_TIMEOUT_S = 5.0
# `pw-dump` rend 146 Kio sur un poste de bureau ; une sortie plus grande que cette borne est refusée.
OUTPUT_LIMIT = 16 * 1024 * 1024
# Un nom de port est `nœud:port` ; ceux que PipeWire rend tiennent dans cette borne.
NAME_LIMIT = 512
# Les messages de `pw-link` suivent la langue du système : la lecture se fait en anglais, jamais selon elle.
LANGUAGE = "C"
UNKNOWN = "unknown"
VERSION_LINE = "Linked with libpipewire "
# Les variables qui disent à un programme de PipeWire où est le serveur et où sont ses réglages.
SERVER_VARIABLES = ("XDG_RUNTIME_DIR", "PIPEWIRE_RUNTIME_DIR", "PIPEWIRE_REMOTE", "HOME")
STDERR_LIMIT = 300
# Ce qu'on garde de la sortie d'erreur : le début, de quoi en tirer STDERR_LIMIT caractères.
STDERR_KEPT = 4096


class JackUnavailable(Exception):
    """`pw-link` ou `pw-dump` manque, ne répond pas ou ne joint pas le serveur de son."""


class LinkRefused(Exception):
    """`pw-link` a refusé de relier ou de délier ; le message nomme les deux ports."""


def _environment():
    """L'environnement des programmes : le chemin des programmes du système, la langue fixe et ce qui
    désigne le serveur, rien d'autre."""
    environment = {"PATH": "/usr/bin:/bin", "LC_ALL": LANGUAGE}
    for name in SERVER_VARIABLES:
        value = os.environ.get(name)
        if value:
            environment[name] = value
    return environment


def _run(arguments, timeout_s):
    """Le code de sortie, la sortie standard (en octets) et le début de la sortie d'erreur d'un programme
    lancé sans interpréteur de commandes. Lève JackUnavailable quand il manque, dépasse le délai ou écrit
    plus que la borne."""
    program = arguments[0]
    try:
        process = subprocess.Popen(
            arguments,
            stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            env=_environment(),
            close_fds=True,
        )
    except OSError as error:
        raise JackUnavailable("cannot start %s: %s" % (program, error.strerror)) from None
    output, errors = bytearray(), bytearray()
    deadline = time.monotonic() + timeout_s
    name = os.path.basename(program)
    selector = selectors.DefaultSelector()
    selector.register(process.stdout, selectors.EVENT_READ, output)
    selector.register(process.stderr, selectors.EVENT_READ, errors)
    try:
        while selector.get_map():
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                raise JackUnavailable("%s did not answer within %g seconds" % (name, timeout_s))
            for key, _ in selector.select(remaining):
                chunk = os.read(key.fd, 65536)
                if not chunk:
                    selector.unregister(key.fileobj)
                elif key.data is output:
                    output += chunk
                    if len(output) > OUTPUT_LIMIT:
                        raise JackUnavailable("%s wrote more than %d bytes" % (name, OUTPUT_LIMIT))
                elif len(errors) < STDERR_KEPT:
                    errors += chunk
        process.wait(timeout=max(deadline - time.monotonic(), 0.001))
    except subprocess.TimeoutExpired:
        raise JackUnavailable("%s did not answer within %g seconds" % (name, timeout_s)) from None
    finally:
        selector.close()
        if process.poll() is None:
            process.kill()
        process.wait()
        process.stdout.close()
        process.stderr.close()
    text = errors.decode("utf-8", "replace").strip()[:STDERR_LIMIT]
    return process.returncode, bytes(output), text


def _type_of(format_dsp):
    """`audio`, `midi` ou `other` d'après le format que PipeWire donne au port."""
    if not isinstance(format_dsp, str):
        return "other"
    lowered = format_dsp.lower()
    if "audio" in lowered:
        return "audio"
    if "midi" in lowered or "ump" in lowered:
        return "midi"
    return "other"


def _kind(item):
    kind = item.get("type") if isinstance(item, dict) else None
    return kind.rsplit(":", 1)[-1] if isinstance(kind, str) else None


def _properties(item):
    info = item.get("info")
    props = info.get("props") if isinstance(info, dict) else None
    return props if isinstance(props, dict) else {}


def _graph():
    """Les ports et les liaisons du serveur, d'après `pw-dump`, avec le compte de ce qui n'a pas pu être
    nommé. Un port porte le nom que `pw-link` lui donne : le nom du nœud, deux-points, le nom du port."""
    code, output, errors = _run([PW_DUMP], CALL_TIMEOUT_S)
    if code != 0:
        raise JackUnavailable("pw-dump failed (code %d): %s" % (code, errors or "no message"))
    try:
        objects = json.loads(output.decode("utf-8", "replace"))
    except ValueError:
        raise JackUnavailable("pw-dump did not write JSON") from None
    if not isinstance(objects, list):
        raise JackUnavailable("pw-dump did not write a list of objects")
    nodes = {}
    for item in objects:
        if _kind(item) == "Node":
            name = _properties(item).get("node.name")
            if isinstance(name, str) and name:
                nodes[item.get("id")] = name
    names = {}
    ports = []
    skipped_ports = 0
    for item in objects:
        if _kind(item) != "Port":
            continue
        props = _properties(item)
        node = nodes.get(props.get("node.id"))
        port = props.get("port.name")
        direction = props.get("port.direction")
        if node is None or not isinstance(port, str) or not port or direction not in ("in", "out"):
            skipped_ports += 1
            continue
        name = "%s:%s" % (node, port)
        names[item.get("id")] = name
        ports.append(
            {
                "name": name,
                "direction": "input" if direction == "in" else "output",
                "type": _type_of(props.get("format.dsp")),
                "physical": props.get("port.physical") is True,
            }
        )
    links = []
    skipped_links = 0
    for item in objects:
        if _kind(item) != "Link":
            continue
        props = _properties(item)
        output_name = names.get(props.get("link.output.port"))
        input_name = names.get(props.get("link.input.port"))
        if output_name is None or input_name is None:
            skipped_links += 1
            continue
        links.append({"output": output_name, "input": input_name})
    ports.sort(key=lambda port: port["name"])
    links.sort(key=lambda link: (link["output"], link["input"]))
    return ports, links, skipped_ports, skipped_links


def ports():
    """Les ports du serveur : `name`, `direction` (`output` ou `input`), `type` (`audio`, `midi` ou `other`)
    et `physical`."""
    return _graph()[0]


def links():
    """Les liaisons du serveur, chacune `{"output": <nom>, "input": <nom>}`."""
    return _graph()[1]


def _checked_name(role, value):
    """Un nom de port tel que `ports()` le rend : du texte qui ne commence pas par un tiret, que `pw-link`
    prendrait pour une option, et sans caractère de contrôle."""
    if (
        not isinstance(value, str)
        or not value
        or len(value) > NAME_LIMIT
        or value.startswith("-")
        or any(ord(character) < 32 or ord(character) == 127 for character in value)
    ):
        raise ValueError(
            "the %s port must be a name given by ports(): text that does not start with a dash" % role
        )
    return value


def _pw_link(flags, output, input, verb):
    output = _checked_name("output", output)
    input = _checked_name("input", input)
    code, _, errors = _run([PW_LINK] + flags + [output, input], CALL_TIMEOUT_S)
    if code != 0:
        raise LinkRefused(
            "pw-link could not %s %s and %s (code %d): %s" % (verb, output, input, code, errors or "no message")
        )


def connect(output, input):
    """Relie le port de sortie `output` au port d'entrée `input`. La liaison reste après le script."""
    _pw_link([], output, input, "link")


def disconnect(output, input):
    """Retire la liaison du port de sortie `output` au port d'entrée `input`."""
    _pw_link(["-d"], output, input, "unlink")


class JackAdapter:
    """Ce dont le cœur a besoin du serveur de son. Chaque appel à PipeWire se fait dans une fonction, pour
    que ce fichier se charge sans lui."""

    app = "jack"

    def app_version(self):
        # Une tentative, jamais une attente : le cœur redemande à chaque connexion tant que la réponse est
        # « unknown ».
        try:
            code, output, _ = _run([PW_LINK, "--version"], VERSION_TIMEOUT_S)
        except JackUnavailable:
            return UNKNOWN
        if code != 0:
            return UNKNOWN
        for line in output.decode("utf-8", "replace").splitlines():
            if line.startswith(VERSION_LINE):
                version = line[len(VERSION_LINE):].strip()
                return version or UNKNOWN
        return UNKNOWN

    def namespace(self):
        """Les noms qu'un script reçoit : les quatre gestes."""
        return {"ports": ports, "links": links, "connect": connect, "disconnect": disconnect}

    def run_on_main(self, function):
        """Ce processus n'est pas une application : rien à qui confier le travail."""
        return function()

    def state(self):
        """Les ports et les liaisons, avec le compte de ceux que `pw-dump` décrit sans nom. Aucune propriété
        d'un client ni titre d'un média : ils portent des noms de compte, de machine et de documents ouverts."""
        found_ports, found_links, skipped_ports, skipped_links = _graph()
        return {
            "ports": found_ports,
            "links": found_links,
            "skipped_ports": skipped_ports,
            "skipped_links": skipped_links,
        }

    def screenshot(self, path):
        """Un graphe de ports n'a pas d'image."""
        return False


ADAPTER = JackAdapter
