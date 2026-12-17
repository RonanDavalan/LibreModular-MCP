"""Tests de bridges/adapters/jack.py contre de faux `pw-link` et `pw-dump`, et sans PipeWire.

Pourquoi ce module existe
L'adaptateur laisse un processus autonome lister et changer les liaisons d'un serveur de son qu'il ne possède
pas. Il doit rendre les ports sous le nom que `pw-link` leur donne, ne jamais rendre ce que les clients du
serveur y écrivent (compte, machine, titre d'un document), refuser un nom que `pw-link` lirait comme une
option, dire les deux ports d'une liaison refusée et rester borné quand un programme ne répond pas ou
n'existe pas. Chaque contrôle s'exécute sur de faux programmes que le test installe, pour que le verdict ne
dépende pas de la machine, et chacun est montré en échec sur une copie de l'adaptateur cassée exprès.
"""

import contextlib
import json
import os
import re
import sys
import time
import unittest

import fake_pipewire as fake
from bridge_support import (
    Client,
    PrivateDir,
    defective_adapter,
    execute,
    load_adapter,
    load_core,
    running,
)

ADAPTER = load_adapter("jack")
CORE = load_core()

METRO = "metro:120_bpm"
DELAY_IN = "jack_delay:in"
CARD_IN = "alsa_output.card:playback_FL"


@contextlib.contextmanager
def server(module, objects=None):
    """Les faux programmes installés dans `module` le temps d'un contrôle ; rend leur répertoire."""
    directory = PrivateDir()
    link, dump = fake.install(directory.path, objects)
    saved = module.PW_LINK, module.PW_DUMP
    module.PW_LINK, module.PW_DUMP = link, dump
    try:
        yield directory.path
    finally:
        module.PW_LINK, module.PW_DUMP = saved
        directory.cleanup()


@contextlib.contextmanager
def environment(**values):
    saved = {name: os.environ.get(name) for name in values}
    for name, value in values.items():
        if value is None:
            os.environ.pop(name, None)
        else:
            os.environ[name] = value
    try:
        yield
    finally:
        for name, value in saved.items():
            if value is None:
                os.environ.pop(name, None)
            else:
                os.environ[name] = value


@contextlib.contextmanager
def constants(module, **values):
    saved = {name: getattr(module, name) for name in values}
    for name, value in values.items():
        setattr(module, name, value)
    try:
        yield
    finally:
        for name, value in saved.items():
            setattr(module, name, value)


@unittest.skipIf(sys.platform == "win32", "PipeWire n'existe pas sous Windows : les faux programmes sont des scripts POSIX")
class CheckCase(unittest.TestCase):
    """Un contrôle rend la liste de ce qui ne va pas : vide sur le vrai adaptateur, non vide sur une copie cassée."""

    def must_pass(self, problems):
        self.assertEqual(problems, [])

    def must_fail(self, problems):
        self.assertNotEqual(problems, [], "the check did not notice the defect")


def state_of(module, capture_path=None):
    with running(CORE, adapter=module.ADAPTER()) as bridge:
        client = Client(bridge.port)
        try:
            client.hello()
            answer = client.request({"id": "r1", "type": "state", "capture_path": capture_path})
        finally:
            client.close()
    return answer


def run_scripts(module, scripts):
    """Les réponses de plusieurs scripts envoyés l'un après l'autre à un même pont."""
    with running(CORE, adapter=module.ADAPTER()) as bridge:
        client = Client(bridge.port)
        try:
            client.hello()
            answers = [client.request(execute(script)) for script in scripts]
        finally:
            client.close()
    return answers


def run_script(module, script):
    return run_scripts(module, [script])[0]


def commands(directory):
    """Les appels reçus par les faux programmes, sans la lecture de la version qui précède chaque pont."""
    return [call for call in fake.calls(directory) if call["argv"] != ["--version"]]


# --------------------------------------------------------------------------
# chargement
# --------------------------------------------------------------------------


class LoadingTests(CheckCase):
    def test_the_file_loads_and_describes_itself_without_pipewire(self):
        module = load_adapter("jack")
        self.assertEqual(module.JackAdapter.app, "jack")
        self.assertEqual(module.DEFAULT_PORT, 9305)
        self.assertIs(module.ADAPTER, module.JackAdapter)
        self.assertFalse(hasattr(module.JackAdapter, "families"))

    def test_the_standard_library_is_all_it_imports(self):
        text = (fake.ROOT / "bridges" / "adapters" / "jack.py").read_text(encoding="utf-8")
        top_level = [line for line in text.splitlines() if re.match(r"(import|from)\s", line)]
        self.assertEqual(sorted(top_level), ["import json", "import os", "import selectors", "import subprocess", "import time"])

    def test_the_programs_are_fixed_paths_and_the_environment_is_read_in_one_place(self):
        text = (fake.ROOT / "bridges" / "adapters" / "jack.py").read_text(encoding="utf-8")
        self.assertEqual(ADAPTER.PW_LINK, "/usr/bin/pw-link")
        self.assertEqual(ADAPTER.PW_DUMP, "/usr/bin/pw-dump")
        self.assertEqual(text.count("os.environ"), 1)

    def test_the_script_receives_the_four_gestures_and_nothing_of_the_server(self):
        with server(ADAPTER):
            answer = run_script(
                ADAPTER,
                "result = sorted(name for name in ('ports', 'links', 'connect', 'disconnect', 'subprocess', 'os') if name in globals())",
            )
        self.assertTrue(answer["ok"], answer)
        self.assertEqual(answer["result"], ["connect", "disconnect", "links", "ports"])

    def test_a_graph_has_no_picture(self):
        with server(ADAPTER):
            answer = state_of(ADAPTER, "/home/alice/capture.png")
        self.assertTrue(answer["ok"])
        self.assertIsNone(answer["screenshot"])


# --------------------------------------------------------------------------
# la version
# --------------------------------------------------------------------------


def check_the_version(module):
    problems = []
    with server(module) as directory:
        if module.JackAdapter().app_version() != "1.4.2":
            problems.append("the version of the default output is not 1.4.2")
        (directory / "version.txt").write_text(
            "pw-link\nCompiled with libpipewire 1.4.0\nLinked with libpipewire 1.4.2\n", encoding="utf-8"
        )
        if module.JackAdapter().app_version() != "1.4.2":
            problems.append("the version is not the one of the linked library")
        (directory / "version.txt").write_text("pw-link\nCompiled with libpipewire 1.4.0\n", encoding="utf-8")
        if module.JackAdapter().app_version() != "unknown":
            problems.append("a missing 'Linked with' line did not give unknown")
        with constants(module, PW_LINK=str(directory / "absent")):
            if module.JackAdapter().app_version() != "unknown":
                problems.append("a missing program did not give unknown")
    return problems


class VersionTests(CheckCase):
    def test_the_version_is_the_linked_library_and_unknown_without_it(self):
        self.must_pass(check_the_version(ADAPTER))

    def test_counter_proof_a_version_read_from_the_compiled_line_is_detected(self):
        defective = defective_adapter(
            "jack", 'VERSION_LINE = "Linked with libpipewire "', 'VERSION_LINE = "Compiled with libpipewire "'
        )
        self.must_fail(check_the_version(defective))


# --------------------------------------------------------------------------
# l'état
# --------------------------------------------------------------------------

EXPECTED_PORTS = [
    {"name": "Midi-Bridge:Through (capture)", "direction": "output", "type": "midi", "physical": True},
    {"name": "Midi-Bridge:Through (playback)", "direction": "input", "type": "midi", "physical": True},
    {"name": "alsa_output.card:monitor_FL", "direction": "output", "type": "audio", "physical": False},
    {"name": CARD_IN, "direction": "input", "type": "audio", "physical": True},
    {"name": "camera:raw", "direction": "output", "type": "other", "physical": False},
    {"name": "camera:video_out", "direction": "output", "type": "other", "physical": False},
    {"name": DELAY_IN, "direction": "input", "type": "audio", "physical": False},
    {"name": "jack_delay:out", "direction": "output", "type": "audio", "physical": False},
    {"name": METRO, "direction": "output", "type": "audio", "physical": False},
]


def check_the_state(module):
    problems = []
    with server(module):
        answer = state_of(module)
    expected = {
        "ports": EXPECTED_PORTS,
        "links": [{"output": METRO, "input": DELAY_IN}],
        "skipped_ports": 2,
        "skipped_links": 1,
    }
    if answer.get("state") != expected:
        problems.append("the state is %s, not %s" % (json.dumps(answer.get("state")), json.dumps(expected)))
    if answer.get("warnings") != []:
        problems.append("unexpected warnings: %s" % answer.get("warnings"))
    return problems


def check_nothing_of_the_clients_is_returned(module):
    problems = []
    with server(module):
        text = json.dumps(state_of(module))
        listing = json.dumps(run_script(module, "result = {'ports': ports(), 'links': links()}"))
    for label, found in (("state", text), ("script", listing)):
        for secret in (fake.SECRET_USER, fake.SECRET_HOST, fake.SECRET_TITLE):
            if secret in found:
                problems.append("the %s holds %r" % (label, secret))
    return problems


class StateTests(CheckCase):
    def test_the_ports_and_links_are_named_as_pw_link_names_them(self):
        self.must_pass(check_the_state(ADAPTER))

    def test_counter_proof_ports_named_by_their_port_name_alone_are_detected(self):
        defective = defective_adapter("jack", 'name = "%s:%s" % (node, port)', 'name = "%s" % port')
        self.must_fail(check_the_state(defective))

    def test_the_properties_of_the_clients_are_never_returned(self):
        self.must_pass(check_nothing_of_the_clients_is_returned(ADAPTER))

    def test_counter_proof_a_name_taken_from_the_nick_of_a_node_leaks_a_title_and_is_detected(self):
        defective = defective_adapter(
            "jack",
            'name = _properties(item).get("node.name")',
            'name = _properties(item).get("node.nick") or _properties(item).get("node.name")',
        )
        self.must_fail(check_nothing_of_the_clients_is_returned(defective))

    def test_the_lists_are_sorted_whatever_the_order_of_the_server(self):
        objects = list(reversed(fake.graph()))
        with server(ADAPTER, objects):
            answer = state_of(ADAPTER)
        self.assertEqual([port["name"] for port in answer["state"]["ports"]], [p["name"] for p in EXPECTED_PORTS])

    def test_an_empty_server_gives_empty_lists_and_no_warning(self):
        with server(ADAPTER, []):
            answer = state_of(ADAPTER)
        self.assertEqual(
            answer["state"], {"ports": [], "links": [], "skipped_ports": 0, "skipped_links": 0}
        )
        self.assertEqual(answer["warnings"], [])


# --------------------------------------------------------------------------
# relier et délier
# --------------------------------------------------------------------------

LINKED = {"output": METRO, "input": DELAY_IN}
NEW_LINK = {"output": METRO, "input": CARD_IN}


def check_a_script_links_and_unlinks(module):
    problems = []
    with server(module) as directory:
        added = run_script(module, "connect(%r, %r)\nresult = links()" % (METRO, CARD_IN))
        if not added.get("ok") or added.get("result") != [NEW_LINK, LINKED]:
            problems.append("after connect, links() is %s" % json.dumps(added.get("result")))
        graph_links = [o for o in fake.read_graph(directory) if o["type"].endswith("Link")]
        if len(graph_links) != 3:
            problems.append("the server holds %d links after connect, not 3 (one is a dangling one)" % len(graph_links))
        removed = run_script(module, "disconnect(%r, %r)\nresult = links()" % (METRO, CARD_IN))
        if not removed.get("ok") or removed.get("result") != [LINKED]:
            problems.append("after disconnect, links() is %s" % json.dumps(removed.get("result")))
        got = [c["argv"] for c in commands(directory)]
        if [METRO, CARD_IN] not in got or ["-d", METRO, CARD_IN] not in got:
            problems.append("pw-link was not given the two ports as they are: %s" % got)
    return problems


def check_a_refusal_names_both_ports(module):
    problems = []
    with server(module):
        again = run_script(module, "x = 1\ny = 2\nconnect(%r, %r)\n" % (METRO, DELAY_IN))
        unknown = run_script(module, "connect(%r, 'nowhere:in')\n" % METRO)
        absent = run_script(module, "disconnect(%r, %r)\n" % (METRO, CARD_IN))
    for label, answer, needed in (
        ("a link that exists", again, [METRO, DELAY_IN, "File exists", "code 255"]),
        ("a port that does not exist", unknown, [METRO, "nowhere:in", "No such file or directory"]),
        ("a link that is not there", absent, [METRO, CARD_IN, "unlink"]),
    ):
        error = answer.get("error") or {}
        if answer.get("ok") or error.get("type") != "LinkRefused":
            problems.append("%s: the script did not fail with LinkRefused: %s" % (label, json.dumps(answer)))
            continue
        for text in needed:
            if text not in error.get("message", ""):
                problems.append("%s: the message does not say %r: %s" % (label, text, error.get("message")))
    if 'File "<libremodular>", line 3' not in ((again.get("error") or {}).get("traceback") or ""):
        problems.append("the trace does not point to the line of the script")
    return problems


BAD_NAMES = ["-d", "--remote=other", "", "a\nb", "a\x00b", "x" * 513, 5, None, ["a"]]


def check_a_name_pw_link_could_read_as_an_option_never_reaches_it(module):
    problems = []
    with server(module) as directory:
        scripts = []
        for bad in BAD_NAMES:
            scripts += [
                "connect(%r, %r)" % (bad, DELAY_IN),
                "connect(%r, %r)" % (METRO, bad),
                "disconnect(%r, %r)" % (bad, DELAY_IN),
            ]
        for script, answer in zip(scripts, run_scripts(module, scripts)):
            if answer.get("ok") or (answer.get("error") or {}).get("type") != "ValueError":
                problems.append("%s was not refused as a ValueError" % script[:40])
        if commands(directory):
            problems.append("pw-link was started for a name it must never receive: %s" % commands(directory))
        if fake.read_graph(directory) != fake.graph():
            problems.append("the graph changed")
    return problems


class LinkTests(CheckCase):
    def test_a_script_links_two_ports_and_unlinks_them_and_each_state_is_read_again(self):
        self.must_pass(check_a_script_links_and_unlinks(ADAPTER))

    def test_counter_proof_a_connect_that_does_nothing_is_detected(self):
        defective = defective_adapter(
            "jack", '    _pw_link([], output, input, "link")', "    return None"
        )
        self.must_fail(check_a_script_links_and_unlinks(defective))

    def test_a_refusal_names_the_two_ports_and_the_trace_points_to_the_script(self):
        self.must_pass(check_a_refusal_names_both_ports(ADAPTER))

    def test_counter_proof_a_refusal_that_names_no_port_is_detected(self):
        defective = defective_adapter(
            "jack",
            '"pw-link could not %s %s and %s (code %d): %s" % (verb, output, input, code, errors or "no message")',
            '"pw-link could not %s the ports (code %d): %s" % (verb, code, errors or "no message")',
        )
        self.must_fail(check_a_refusal_names_both_ports(defective))

    def test_a_name_that_is_not_a_clean_port_name_never_reaches_pw_link(self):
        self.must_pass(check_a_name_pw_link_could_read_as_an_option_never_reaches_it(ADAPTER))

    def test_counter_proof_a_name_with_a_leading_dash_reaching_pw_link_is_detected(self):
        defective = defective_adapter("jack", '        or value.startswith("-")\n', "")
        self.must_fail(check_a_name_pw_link_could_read_as_an_option_never_reaches_it(defective))


# --------------------------------------------------------------------------
# ce que les programmes reçoivent
# --------------------------------------------------------------------------

SERVER_ENVIRONMENT = {
    "XDG_RUNTIME_DIR": "/run/user/1000",
    "PIPEWIRE_RUNTIME_DIR": "/run/user/1000/pw",
    "PIPEWIRE_REMOTE": "pipewire-test",
    "HOME": "/home/alice",
}


def check_the_programs_receive_only_what_they_need(module):
    problems = []
    given = dict(SERVER_ENVIRONMENT, LIBREMODULAR_TOKEN_PATH="/home/alice/token", SECRET_VARIABLE="s3cret",
                 LANG="fr_FR.UTF-8", LC_ALL="fr_FR.UTF-8")
    with server(module) as directory, environment(**given):
        state_of(module)
        run_script(module, "connect(%r, %r)" % (METRO, DELAY_IN))
        calls = fake.calls(directory)
    expected = dict(SERVER_ENVIRONMENT, PATH="/usr/bin:/bin", LC_ALL="C")
    if not calls:
        problems.append("no program was run")
    for call in calls:
        seen = {name: value for name, value in call["env"].items() if name != "LC_CTYPE"}
        if seen != expected:
            problems.append("%s received %s, not %s" % (call["program"], json.dumps(seen, sort_keys=True),
                                                      json.dumps(expected, sort_keys=True)))
    refusal = [c for c in calls if c["program"] == "pw-link" and c["argv"] == [METRO, DELAY_IN]]
    if not refusal:
        problems.append("the refused link was not attempted")
    return problems


def check_the_messages_do_not_follow_the_language_of_the_system(module):
    with server(module), environment(LANG="fr_FR.UTF-8", LC_ALL="fr_FR.UTF-8"):
        answer = run_script(module, "connect(%r, %r)" % (METRO, DELAY_IN))
    message = (answer.get("error") or {}).get("message", "")
    return [] if "File exists" in message else ["the message follows the language: %s" % message]


class ProgramTests(CheckCase):
    def test_the_programs_receive_the_server_variables_and_nothing_else(self):
        self.must_pass(check_the_programs_receive_only_what_they_need(ADAPTER))

    def test_counter_proof_programs_that_inherit_the_whole_environment_are_detected(self):
        defective = defective_adapter(
            "jack", 'environment = {"PATH": "/usr/bin:/bin", "LC_ALL": LANGUAGE}', "environment = dict(os.environ)"
        )
        self.must_fail(check_the_programs_receive_only_what_they_need(defective))

    def test_a_message_of_pw_link_is_read_in_english_whatever_the_language_of_the_system(self):
        self.must_pass(check_the_messages_do_not_follow_the_language_of_the_system(ADAPTER))

    def test_counter_proof_a_language_left_to_the_system_is_detected(self):
        defective = defective_adapter("jack", '"LC_ALL": LANGUAGE}', '"LC_ALL": os.environ.get("LC_ALL", "C")}')
        self.must_fail(check_the_messages_do_not_follow_the_language_of_the_system(defective))


# --------------------------------------------------------------------------
# quand le serveur ne répond pas
# --------------------------------------------------------------------------


def warning_of(module, mode, **limits):
    """L'avertissement d'un état demandé quand `pw-dump` est dans le mode `mode`."""
    with server(module) as directory, constants(module, **limits):
        (directory / "dump-mode").write_text(mode, encoding="utf-8")
        answer = state_of(module)
    warnings = [w for w in answer["warnings"] if w.startswith("state unavailable")]
    return answer, (warnings[0] if warnings else "")


def check_the_failures_are_said(module):
    problems = []
    cases = (
        ("down", {}, "JackUnavailable: pw-dump failed (code 255): can't connect: Host is down"),
        ("garbage", {}, "JackUnavailable: pw-dump did not write JSON"),
        ("huge", {"OUTPUT_LIMIT": 100}, "JackUnavailable: pw-dump wrote more than 100 bytes"),
        ("slow", {"CALL_TIMEOUT_S": 0.5}, "JackUnavailable: pw-dump did not answer within 0.5 seconds"),
    )
    try:
        for mode, limits, needed in cases:
            answer, warning = warning_of(module, mode, **limits)
            if needed not in warning or answer["state"] != {}:
                problems.append("%s: warning %r, state %s" % (mode, warning, json.dumps(answer["state"])))
        with server(module) as directory, constants(module, PW_DUMP=str(directory / "absent")):
            answer = state_of(module)
    except TimeoutError:
        return problems + ["the bridge did not answer: a program that hangs held it"]
    if not any("cannot start" in warning for warning in answer["warnings"]):
        problems.append("a missing pw-dump was not said: %s" % answer["warnings"])
    return problems


class FailureTests(CheckCase):
    def test_a_server_that_is_down_a_program_that_lies_or_hangs_or_is_missing_is_said_in_the_state(self):
        self.must_pass(check_the_failures_are_said(ADAPTER))

    def test_counter_proof_a_wait_without_a_delay_is_detected(self):
        defective = defective_adapter(
            "jack",
            "selector.select(remaining)",
            "selector.select()",
        )
        self.must_fail(check_the_failures_are_said(defective))

    def test_a_program_that_keeps_writing_is_stopped_at_the_limit_not_read_to_its_end(self):
        started = time.monotonic()
        answer, warning = warning_of(ADAPTER, "endless", OUTPUT_LIMIT=100)
        self.assertIn("JackUnavailable: pw-dump wrote more than 100 bytes", warning)
        self.assertLess(time.monotonic() - started, 1.5)

    def test_a_script_fails_with_the_reason_when_the_server_is_down(self):
        with server(ADAPTER) as directory:
            (directory / "dump-mode").write_text("down", encoding="utf-8")
            answer = run_script(ADAPTER, "result = ports()")
        error = answer["error"]
        self.assertFalse(answer["ok"])
        self.assertEqual(error["type"], "JackUnavailable")
        self.assertIn("Host is down", error["message"])
        self.assertIn('File "<libremodular>", line 1', error["traceback"])

    def test_the_version_stays_unknown_and_the_state_says_so_when_pw_link_is_missing(self):
        with server(ADAPTER) as directory, constants(ADAPTER, PW_LINK=str(directory / "absent")):
            answer = state_of(ADAPTER)
        self.assertIn("the jack scripting API cannot be imported in this process", answer["warnings"][0])


if __name__ == "__main__":
    unittest.main()
