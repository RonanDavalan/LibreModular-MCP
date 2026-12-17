# stellarium.run.py — l'amorce du moteur `stellarium`, à la suite de `media.page.py` et `display.page.py`.
# Pourquoi : Stellarium ne dessine qu'avec un écran et OpenGL, et après un script fautif il tourne sans fin.
# L'amorce lui donne un Xvfb du bac et un dossier utilisateur neuf, prend l'image quand le script finit, et
# l'arrête à la première erreur qu'il écrit.
import configparser
import json
import os
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import threading

compiler, program, server_program, shim_source, defaults, script = sys.argv[1:7]
FIRST_SIZE = (1920, 1080)
SMALLEST = 200
LARGEST = (3840, 2160)
# Ce que Stellarium écrit quand le script n'est pas joué, ou quand il remplace une date par « maintenant ».
ERRORS = (b"script error:", b"jdFromDateString error:")
ERROR_DELAY = 0.5
KEPT_LINES = 30
SHOT = "lmm-sky"
SKY = "LMM_SKY "
# Sur la première ligne du script, pour que ses numéros de ligne restent les siens.
PRELUDE = "core.setGuiVisible(false); core.setTimeRate(0); "
EPILOGUE = """
;core.wait(1);
core.screenshot("%s", false, "", true, "png");
core.wait(1);
core.output("%s" + JSON.stringify({date_utc: core.getDate("utc"), location: core.getObserverLocation(),
    place: core.getObserverLocationInfo()}));
core.quitStellarium();
""" % (SHOT, SKY)


def size_of(source):
    """La taille demandée par une ligne `// size: 3840x2160` du script."""
    found = re.search(r"^\s*//\s*size:\s*(\S*)", source, re.MULTILINE)
    if found is None:
        return FIRST_SIZE
    words = re.fullmatch(r"(\d+)x(\d+)", found.group(1))
    if words is None or not all(SMALLEST <= int(word) <= most for word, most in zip(words.groups(), LARGEST)):
        fail("size is WIDTHxHEIGHT from %d to %dx%d, not %r" % ((SMALLEST,) + LARGEST + (found.group(1),)))
    return int(words.group(1)), int(words.group(2))


def configure(directory, width, height):
    """Les réglages de l'installation, sans greffon, sans réseau, en anglais, à la taille demandée."""
    config = configparser.ConfigParser(interpolation=None, strict=False)
    config.optionxform = str
    if not config.read(defaults, encoding="utf-8"):
        fail("the default settings of Stellarium cannot be read: %s" % defaults)
    wanted = {
        "plugins_load_at_startup": {name: "false" for name in config["plugins_load_at_startup"]}
        if config.has_section("plugins_load_at_startup") else {},
        "video": {"fullscreen": "false"},
        "localization": {"app_locale": "en", "sky_locale": "en"},
        "search": {"flag_search_online": "false"},
        "init_location": {"location": "Paris, Western Europe"},
        "gui": {"screen_font_size": str(max(8, round(13 * height / 1080)))},
        "main": {
            "screenshot_custom_size": "true", "screenshot_custom_width": str(width),
            "screenshot_custom_height": str(height),
        },
    }
    for section, values in wanted.items():
        if not config.has_section(section):
            config.add_section(section)
        config[section].update(values)
    with open(os.path.join(directory, "config.ini"), "w", encoding="utf-8") as out:
        config.write(out)


def play(environment, connect, arguments):
    """Joue le script et rend `(code, erreur vue, dernières lignes)`."""
    player = subprocess.Popen(
        [program] + arguments, env=environment, pass_fds=(connect.fileno(),), stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
    )
    failed, last = None, []
    for line in player.stdout:
        last.append(line)
        del last[:-KEPT_LINES]
        if any(mark in line for mark in ERRORS):
            sys.stderr.buffer.write(line)
            sys.stderr.flush()
            if failed is None:
                failed = threading.Timer(ERROR_DELAY, player.kill)
                failed.start()
    code = player.wait()
    if failed is not None:
        failed.cancel()
    return code, failed is not None, b"".join(last).decode(errors="replace")


def written(directory):
    """Les lignes de `core.output`, et le ciel que l'épilogue y a noté."""
    sky, lines = None, []
    try:
        with open(os.path.join(directory, "output.txt"), encoding="utf-8", errors="replace") as handle:
            for line in handle.read().splitlines():
                if line.startswith(SKY):
                    sky = json.loads(line[len(SKY):])
                else:
                    lines.append(line)
    except (FileNotFoundError, ValueError):
        pass
    return sky, lines


signal.signal(signal.SIGPIPE, signal.SIG_DFL)
with open(script, encoding="utf-8") as handle:
    source = handle.read()
width, height = size_of(source)
# Une application qui s'arrête au milieu de son script ne finit plus : mesuré avec l'épilogue qui suit.
if "quitStellarium" in source:
    fail("do not call core.quitStellarium: the picture is taken and Stellarium is closed when the script ends")
picture = shared("stellarium.png")
scratch = tempfile.mkdtemp(prefix="lmm-stellarium-")
user, shots, home = (os.path.join(scratch, name) for name in ("user", "shots", "home"))
for directory in (user, shots, home):
    os.mkdir(directory)
configure(user, width, height)
whole = os.path.join(scratch, "script.ssc")
with open(whole, "w", encoding="utf-8") as out:
    out.write(PRELUDE + source + EPILOGUE)
environment = dict(os.environ, HOME=home, LIBGL_ALWAYS_SOFTWARE="1",
                   LD_PRELOAD=build_shim(compiler, shim_source, scratch))
environment.pop("DISPLAY", None)
server, number, connect = start_display(server_program, environment, scratch)
try:
    code, failed, last = play(
        dict(environment, DISPLAY=":" + number, LMM_X_CONNECT=str(connect.fileno()), QT_QPA_PLATFORM="xcb"),
        connect,
        ["--user-dir", user, "--screenshot-dir", shots, "--startup-script", whole],
    )
finally:
    server.kill()
    server.wait()
sky, lines = written(user)
for line in lines:
    print(line)
shot = os.path.join(shots, SHOT + ".png")
if failed:
    sys.exit(1)
if code != 0:
    fail("Stellarium ended with code %d:\n%s" % (code, tail(last)))
if sky is None or not os.path.isfile(shot):
    fail("no picture was taken: do not call core.quitStellarium, the picture is taken when the script ends")
# Les images que le script a prises lui-même, puis la dernière, qui est celle que l'état relit.
for name in sorted(os.listdir(shots)):
    if name != SHOT + ".png" and name.endswith(".png"):
        other = shared("stellarium-" + name)
        shutil.copyfile(os.path.join(shots, name), hidden_path(other))
        os.replace(hidden_path(other), other)
shutil.copyfile(shot, hidden_path(picture))
publish(hidden_path(picture), picture, {"sky": sky})
print("LMM_RESULT: " + json.dumps(sky))
