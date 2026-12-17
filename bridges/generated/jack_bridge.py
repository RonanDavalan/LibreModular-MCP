# Généré par scripts/build_bridges.py à partir de bridges/_core.py et bridges/adapters/jack.py.
# Ne pas modifier : changer ces fichiers puis lancer python3 scripts/build_bridges.py.
# Ne contient aucun jeton : le pont le lit dans LIBREMODULAR_TOKEN_PATH ou au chemin par défaut.

"""Cœur commun des ponts de LibreModular-MCP : protocole, jeton et exécution des scripts.

Pourquoi ce module existe
Un pont exécute des scripts avec les droits de l'utilisateur dans une application. Qui peut lui
parler, combien il lit et comment un script s'exécute sont décidés une seule fois, ici, pour
qu'une application n'ajoute qu'un adaptateur et qu'aucun adaptateur ne puisse affaiblir un contrôle.
"""

import contextlib
import errno
import hmac
import io
import json
import os
import socket
import stat
import sys
import threading
import time
import traceback

# La seule adresse sur laquelle un pont écoute. C'est une constante exprès : aucun paramètre,
# variable d'environnement ou clé de configuration ne peut la changer.
LISTEN_ADDRESS = "127.0.0.1"
PROTOCOL_VERSION = 1
BRIDGE_VERSION = "2"
# Une ligne plus longue que cela, en octets et sans son saut de ligne, ferme la connexion.
MAX_LINE_BYTES = 8 * 1024 * 1024
# Combien de temps une nouvelle connexion peut rester silencieuse avant sa première ligne.
HELLO_TIMEOUT_S = 5.0
# Le nom de fichier sous lequel les scripts sont compilés, pour que les traces d'appels pointent vers leur texte.
SCRIPT_FILENAME = "<libremodular>"
# Ce qu'un adaptateur rapporte comme version quand l'API de l'application ne peut pas être importée.
UNKNOWN_VERSION = "unknown"
# Les fichiers créés pendant qu'un script ou une capture s'exécute sont privés à l'utilisateur.
PRIVATE_UMASK = 0o077
TOKEN_HEX_LENGTH = 64
TOKEN_READ_CAP = 4096

_READ_CHUNK = 64 * 1024
_ACCEPT_POLL_S = 0.2
_LISTEN_BACKLOG = 8
# Combien de connexions de trop peuvent attendre en même temps leur réponse `busy` ; les suivantes
# sont fermées sans être lues.
_MAX_TURNED_AWAY = 8
# Ce qu'un script peut afficher, par flux, avant que le reste soit jeté.
_CAPTURE_LIMIT = MAX_LINE_BYTES // 16
# Chaque texte d'une réponse qui ne tiendrait pas dans une ligne est coupé à cette longueur.
_FALLBACK_TEXT = 64 * 1024
_TRUNCATED = "\n[truncated by the bridge]"
_WARNING = "libremodular bridge warning: "
_HEX_DIGITS = b"0123456789abcdefABCDEF"


class BridgeError(Exception):
    """Le pont ne peut pas démarrer. Le message ne contient jamais le jeton."""


# --------------------------------------------------------------------------
# Le jeton
# --------------------------------------------------------------------------


def _checked_token(data, path):
    """Le jeton lu, sans ses sauts de ligne finaux, ou l'erreur d'un fichier qui n'en est pas un."""
    while data.endswith(b"\n"):
        data = data[:-1]
    if len(data) != TOKEN_HEX_LENGTH or any(byte not in _HEX_DIGITS for byte in data):
        raise BridgeError(
            "the token file %s does not hold a token made by libremodular-mcp init" % path
        )
    return data


def _read_token(token_path):
    """Lit le jeton dans un fichier ordinaire privé de l'utilisateur courant."""
    if os.name == "nt":
        return _read_token_windows(token_path)
    return _read_token_unix(token_path)


def _read_token_unix(token_path):
    """Lit le jeton dans un fichier ordinaire privé de l'utilisateur courant."""
    path = os.fspath(token_path)
    flags = os.O_RDONLY | os.O_NOFOLLOW | os.O_CLOEXEC | os.O_NONBLOCK | os.O_NOCTTY
    try:
        descriptor = os.open(path, flags)
    except OSError as error:
        if error.errno == errno.ELOOP:
            raise BridgeError("the token file %s is a symbolic link" % path) from None
        raise BridgeError(
            "cannot open the token file %s: %s" % (path, error.strerror)
        ) from None
    try:
        info = os.fstat(descriptor)
        if not stat.S_ISREG(info.st_mode):
            raise BridgeError("the token file %s is not a regular file" % path)
        if info.st_uid != os.geteuid():
            raise BridgeError("the token file %s belongs to another user" % path)
        if info.st_mode & 0o077:
            raise BridgeError(
                "the token file %s is open to the group or to others; run chmod 600 on it"
                % path
            )
        data = b""
        while len(data) <= TOKEN_READ_CAP:
            chunk = os.read(descriptor, TOKEN_READ_CAP + 1 - len(data))
            if not chunk:
                break
            data += chunk
    finally:
        os.close(descriptor)
    return _checked_token(data, path)


_FILE_ATTRIBUTE_REPARSE_POINT = 0x400


def _windows_file_is_private(path):
    """Vrai quand le propriétaire du fichier est l'utilisateur et que sa liste de contrôle d'accès ne
    donne aucun droit à un autre compte que l'utilisateur, SYSTEM et les administrateurs. Toute erreur
    de l'API rend faux : un contrôle impossible n'est pas un contrôle réussi."""
    import ctypes
    from ctypes import wintypes

    advapi32 = ctypes.WinDLL("advapi32", use_last_error=True)
    kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel32.GetCurrentProcess.restype = wintypes.HANDLE
    kernel32.LocalFree.argtypes = [ctypes.c_void_p]
    pointer = ctypes.c_void_p
    advapi32.OpenProcessToken.argtypes = [wintypes.HANDLE, wintypes.DWORD, ctypes.POINTER(wintypes.HANDLE)]
    advapi32.GetTokenInformation.argtypes = [
        wintypes.HANDLE, ctypes.c_int, pointer, wintypes.DWORD, ctypes.POINTER(wintypes.DWORD)
    ]
    advapi32.GetLengthSid.argtypes = [pointer]
    advapi32.GetLengthSid.restype = wintypes.DWORD
    advapi32.EqualSid.argtypes = [pointer, pointer]
    advapi32.CreateWellKnownSid.argtypes = [ctypes.c_int, pointer, pointer, ctypes.POINTER(wintypes.DWORD)]
    advapi32.GetNamedSecurityInfoW.argtypes = [
        wintypes.LPCWSTR, ctypes.c_int, wintypes.DWORD,
        ctypes.POINTER(pointer), ctypes.POINTER(pointer), ctypes.POINTER(pointer),
        ctypes.POINTER(pointer), ctypes.POINTER(pointer),
    ]
    advapi32.GetNamedSecurityInfoW.restype = wintypes.DWORD
    advapi32.GetAclInformation.argtypes = [pointer, pointer, wintypes.DWORD, ctypes.c_int]
    advapi32.GetAce.argtypes = [pointer, wintypes.DWORD, ctypes.POINTER(pointer)]

    def token_sid(information_class):
        token = wintypes.HANDLE()
        if not advapi32.OpenProcessToken(kernel32.GetCurrentProcess(), 0x8, ctypes.byref(token)):
            raise OSError("OpenProcessToken")
        try:
            needed = wintypes.DWORD()
            advapi32.GetTokenInformation(token, information_class, None, 0, ctypes.byref(needed))
            buffer = ctypes.create_string_buffer(needed.value)
            if not advapi32.GetTokenInformation(
                token, information_class, buffer, needed, ctypes.byref(needed)
            ):
                raise OSError("GetTokenInformation")
            sid = ctypes.cast(buffer, ctypes.POINTER(pointer))[0]
            length = advapi32.GetLengthSid(sid)
            return ctypes.create_string_buffer(ctypes.string_at(sid, length), length)
        finally:
            kernel32.CloseHandle(token)

    def well_known(kind):
        buffer = ctypes.create_string_buffer(68)
        size = wintypes.DWORD(68)
        if not advapi32.CreateWellKnownSid(kind, None, buffer, ctypes.byref(size)):
            raise OSError("CreateWellKnownSid")
        return buffer

    mine = [token_sid(1), token_sid(4)]
    # Administrateurs, SYSTEM, et les deux identités qui désignent le propriétaire du fichier, déjà contrôlé.
    trusted = mine + [well_known(26), well_known(22), well_known(27), well_known(71)]

    def equal(first, second):
        return bool(advapi32.EqualSid(ctypes.addressof(first), second))

    owner, dacl, descriptor = pointer(), pointer(), pointer()
    status = advapi32.GetNamedSecurityInfoW(
        path, 1, 0x1 | 0x4, ctypes.byref(owner), None, ctypes.byref(dacl), None, ctypes.byref(descriptor)
    )
    if status != 0 or not owner.value or not dacl.value:
        return False
    try:
        if not any(equal(sid, owner) for sid in mine + trusted[2:]):
            return False
        information = (wintypes.DWORD * 3)()
        if not advapi32.GetAclInformation(dacl, information, 12, 2):
            return False
        for index in range(information[0]):
            entry = pointer()
            if not advapi32.GetAce(dacl, index, ctypes.byref(entry)):
                return False
            kind = ctypes.string_at(entry, 1)[0]
            if kind in (1, 6, 10, 12):
                continue
            if kind != 0:
                return False
            if ctypes.c_uint32.from_address(entry.value + 4).value == 0:
                continue
            sid = pointer(entry.value + 8)
            if not any(equal(trusted_sid, sid) for trusted_sid in trusted):
                return False
        return True
    finally:
        kernel32.LocalFree(descriptor)


def _read_token_windows(token_path):
    """Lit le jeton dans un fichier ordinaire, sans point d'analyse, privé à l'utilisateur."""
    path = os.fspath(token_path)
    try:
        info = os.lstat(path)
    except OSError as error:
        raise BridgeError("cannot open the token file %s: %s" % (path, error.strerror)) from None
    if info.st_file_attributes & _FILE_ATTRIBUTE_REPARSE_POINT:
        raise BridgeError("the token file %s is a link" % path)
    if stat.S_IFMT(info.st_mode) != stat.S_IFREG:
        raise BridgeError("the token file %s is not a regular file" % path)
    try:
        private = _windows_file_is_private(path)
    except Exception:
        private = False
    if not private:
        raise BridgeError(
            "the token file %s is open to another account or belongs to one; "
            "run icacls on it to keep only your own access" % path
        )
    try:
        with open(path, "rb") as handle:
            data = handle.read(TOKEN_READ_CAP + 1)
    except OSError as error:
        raise BridgeError("cannot open the token file %s: %s" % (path, error.strerror)) from None
    return _checked_token(data, path)


# --------------------------------------------------------------------------
# Lignes et réponses
# --------------------------------------------------------------------------


class _LineReader:
    """Lit des lignes sur une socket sans jamais tenir beaucoup plus d'une ligne."""

    def __init__(self, connection):
        self._connection = connection
        self._buffer = bytearray()

    def read_line(self, deadline):
        """Une ligne sans son saut de ligne ; None quand la connexion se termine, que l'échéance
        monotone `deadline` passe, ou que la ligne dépasse MAX_LINE_BYTES."""
        while True:
            end = self._buffer.find(b"\n")
            if end >= 0:
                if end > MAX_LINE_BYTES:
                    return None
                line = bytes(self._buffer[:end])
                del self._buffer[: end + 1]
                return line
            if len(self._buffer) > MAX_LINE_BYTES:
                return None
            if deadline is None:
                self._connection.settimeout(None)
            else:
                remaining = deadline - time.monotonic()
                if remaining <= 0:
                    return None
                self._connection.settimeout(remaining)
            room = min(_READ_CHUNK, MAX_LINE_BYTES + 1 - len(self._buffer))
            try:
                chunk = self._connection.recv(room)
            except socket.timeout:
                return None
            except OSError:
                return None
            if not chunk:
                return None
            self._buffer += chunk


def _parse_object(line):
    """L'objet JSON qu'une ligne contient, ou None pour tout autre contenu."""
    try:
        value = json.loads(line.decode("utf-8"))
    except Exception:
        return None
    return value if isinstance(value, dict) else None


def _dump(value):
    # Un substitut isolé ne peut pas voyager en UTF-8 : il devient un caractère de remplacement.
    text = json.dumps(value, ensure_ascii=False, allow_nan=False, separators=(",", ":"))
    return text.encode("utf-8", "replace")


def _json_copy(value):
    """Une copie JSON simple de `value`, ou une exception quand elle n'est pas sérialisable."""
    return json.loads(json.dumps(value, allow_nan=False))


def _cut(text):
    if isinstance(text, str) and len(text) > _FALLBACK_TEXT:
        return text[:_FALLBACK_TEXT] + _TRUNCATED
    return text


def _encode(answer):
    """La réponse en une seule ligne qui tient dans MAX_LINE_BYTES."""
    try:
        line = _dump(answer)
    except (TypeError, ValueError):
        line = None
    if line is not None and len(line) <= MAX_LINE_BYTES:
        return line
    smaller = dict(answer)
    warning = "the answer was too large for one protocol line and was reduced\n"
    if "result" in smaller:
        smaller["result"] = None
        smaller["stderr"] = _cut(smaller.get("stderr", "")) + "\n" + _WARNING + warning
    if "state" in smaller:
        smaller["state"] = {}
        smaller["warnings"] = [_cut(item) for item in smaller.get("warnings", [])[:16]]
        smaller["warnings"].append(warning.strip())
    for key in ("stdout", "stderr"):
        if key in smaller:
            smaller[key] = _cut(smaller[key])
    error = smaller.get("error")
    if isinstance(error, dict):
        smaller["error"] = {key: _cut(value) for key, value in error.items()}
    try:
        line = _dump(smaller)
    except (TypeError, ValueError):
        line = None
    if line is not None and len(line) <= MAX_LINE_BYTES:
        return line
    return _dump(
        {
            "id": answer.get("id"),
            "ok": False,
            "error": {
                "type": "AnswerTooLarge",
                "message": "the answer could not fit in one protocol line",
                "traceback": "",
            },
        }
    )


def _send(connection, answer):
    connection.sendall(_encode(answer) + b"\n")


def _failure(kind, message, traceback_text=""):
    return {
        "ok": False,
        "error": {"type": kind, "message": message, "traceback": traceback_text},
    }


def _text_of(error):
    try:
        return str(error)
    except Exception:
        return "<the exception could not be shown>"


def _peer_allowed(peer):
    return isinstance(peer, tuple) and len(peer) >= 1 and peer[0] == LISTEN_ADDRESS


# --------------------------------------------------------------------------
# Exécuter un script
# --------------------------------------------------------------------------


class _Capture(io.TextIOBase):
    """Recueille ce qu'un script affiche, jusqu'à une borne, pour qu'une boucle d'affichages sans fin
    ne puisse pas épuiser la mémoire de l'application."""

    encoding = "utf-8"
    errors = "strict"

    def __init__(self):
        super().__init__()
        self._parts = []
        self._size = 0
        self._dropped = False

    def writable(self):
        return True

    def write(self, text):
        if not isinstance(text, str):
            raise TypeError("write() argument must be str, not %s" % type(text).__name__)
        room = _CAPTURE_LIMIT - self._size
        if room > 0:
            kept = text[:room]
            self._parts.append(kept)
            self._size += len(kept)
        if len(text) > max(room, 0):
            self._dropped = True
        return len(text)

    def text(self):
        joined = "".join(self._parts)
        return joined + _TRUNCATED if self._dropped else joined


def _with_private_umask(function, *arguments):
    """Exécute `function` avec le masque de création privé, rétabli ensuite quoi qu'il arrive."""
    previous = os.umask(PRIVATE_UMASK)
    try:
        return function(*arguments)
    finally:
        os.umask(previous)


def _script_error(error):
    """Le type, le message et la trace d'appels standard de `error`, à partir du script : les cadres
    du pont lui-même sont laissés de côté."""
    frames = error.__traceback__
    while frames is not None and frames.tb_frame.f_code.co_filename != SCRIPT_FILENAME:
        frames = frames.tb_next
    return {
        "type": type(error).__name__,
        "message": _text_of(error),
        "traceback": "".join(traceback.format_exception(type(error), error, frames)),
    }


def _script_result(namespace):
    """Le `result` que le script a laissé, et un avertissement quand il ne peut pas être envoyé."""
    if "result" not in namespace:
        return None, ""
    value = namespace["result"]
    try:
        return _json_copy(value), ""
    except Exception as error:
        return None, "%sresult of type %s is not JSON serialisable (%s); null returned\n" % (
            _WARNING,
            type(value).__name__,
            type(error).__name__,
        )


def _run_script(adapter, script, work_dir, extra=(), shared_dir=None):
    """Compile et exécute un script dans un espace de noms neuf ; ne lève jamais pour ce que fait
    le script, SystemExit compris. `extra` contient les arguments qu'un adaptateur qui sert
    plusieurs familles prend après les arguments habituels. Un adaptateur qui a une méthode
    `script_scope()` (un gestionnaire de contexte) l'a ouverte pendant l'exécution du script seulement.
    Une méthode `after_script()` est appelée après un script réussi et peut rendre un avertissement."""
    namespace = {"__name__": "__main__"}
    namespace.update(adapter.namespace(*extra))
    namespace["LMM_WORK_DIR"] = work_dir
    if shared_dir is not None:
        namespace["LMM_SHARED_DIR"] = shared_dir
    stdout, stderr = _Capture(), _Capture()
    outcome = {}
    scope = getattr(adapter, "script_scope", None)

    def run():
        saved = sys.stdout, sys.stderr
        sys.stdout, sys.stderr = stdout, stderr
        try:
            code = compile(script, SCRIPT_FILENAME, "exec", dont_inherit=True)
            with scope() if scope is not None else contextlib.nullcontext():
                exec(code, namespace)
        except BaseException as error:  # un script ne doit jamais arrêter le pont
            outcome["error"] = _script_error(error)
        finally:
            sys.stdout, sys.stderr = saved

    _with_private_umask(run)
    error = outcome.get("error")
    result, warning = (None, "") if error else _script_result(namespace)
    if warning:
        stderr.write(warning)
    after = getattr(adapter, "after_script", None)
    if error is None and after is not None:
        try:
            trouble = _with_private_umask(after)
        except Exception as failure:
            trouble = "after_script failed: %s" % type(failure).__name__
        if trouble:
            stderr.write("%s%s\n" % (_WARNING, trouble))
    return {
        "ok": error is None,
        "stdout": stdout.text(),
        "stderr": stderr.text(),
        "result": result,
        "error": error,
    }


# --------------------------------------------------------------------------
# Le serveur
# --------------------------------------------------------------------------


def _version_of(adapter, on_main=False):
    """La version que l'adaptateur rapporte, ou UNKNOWN_VERSION. `on_main` la demande là où
    l'adaptateur exécute les appels de l'application au lieu de ce fil."""
    try:
        version = adapter.run_on_main(adapter.app_version) if on_main else adapter.app_version()
    except Exception:
        return UNKNOWN_VERSION
    return version if isinstance(version, str) and version else UNKNOWN_VERSION


def _discard(connection):
    try:
        connection.close()
    except OSError:
        pass


def _families_of(adapter):
    """Les familles qu'un adaptateur sert avec un seul pont, ou None quand il sert une seule
    application : son attribut `families`, un n-uplet de noms."""
    families = getattr(adapter, "families", None)
    if families is None:
        return None
    if (
        not isinstance(families, tuple)
        or not families
        or not all(isinstance(name, str) and name for name in families)
    ):
        raise BridgeError("the adapter's families must be a non-empty tuple of names")
    return families


class _Bridge:
    """Une socket d'écoute et au plus une connexion servie à la fois ; une connexion de trop
    qui présente le jeton apprend que le pont est occupé."""

    def __init__(self, adapter, port, token, hello_timeout):
        app = getattr(adapter, "app", None)
        if not isinstance(app, str) or not app:
            raise BridgeError("the adapter has no application name")
        self._adapter = adapter
        self._app = app
        self._families = _families_of(adapter)
        # Lu ici, dans le fil qui démarre le pont. Tant qu'elle est inconnue, l'application n'est peut-être
        # tout simplement pas prête : _current_version redemande.
        self._app_version = _version_of(adapter)
        self._token = token
        self._hello_timeout = hello_timeout
        self._stop = threading.Event()
        self._lock = threading.Lock()
        self._active = None
        self._turned_away = set()
        listener = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        try:
            # Sous Windows SO_REUSEADDR laisserait un autre processus lier le même port.
            if os.name == "nt":
                listener.setsockopt(socket.SOL_SOCKET, socket.SO_EXCLUSIVEADDRUSE, 1)
            else:
                listener.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
            listener.bind((LISTEN_ADDRESS, port))
            listener.listen(_LISTEN_BACKLOG)
            listener.settimeout(_ACCEPT_POLL_S)
        except BaseException:
            listener.close()
            raise
        self._listener = listener
        self.port = listener.getsockname()[1]
        self._thread = threading.Thread(
            target=self._accept_loop, name="libremodular-bridge", daemon=True
        )

    def begin(self):
        self._thread.start()

    def close(self):
        self._stop.set()
        _discard(self._listener)
        with self._lock:
            open_connections = [self._active, *self._turned_away]
        for connection in open_connections:
            if connection is None:
                continue
            try:
                connection.shutdown(socket.SHUT_RDWR)
            except OSError:
                pass
        if self._thread.is_alive() and self._thread is not threading.current_thread():
            self._thread.join(timeout=2.0)

    def _accept_loop(self):
        while not self._stop.is_set():
            try:
                connection, peer = self._listener.accept()
            except socket.timeout:
                continue
            except OSError:
                if self._stop.is_set():
                    break
                time.sleep(_ACCEPT_POLL_S)
                continue
            if not _peer_allowed(peer):
                _discard(connection)
                continue
            with self._lock:
                taken = self._active is not None
                if not taken:
                    self._active = connection
            if taken:
                self._turn_away(connection)
                continue
            worker = threading.Thread(
                target=self._serve,
                args=(connection,),
                name="libremodular-bridge-connection",
                daemon=True,
            )
            worker.start()

    def _turn_away(self, connection):
        """Répond `busy` à une connexion de trop, dans un fil à elle pour que l'écoute continue."""
        with self._lock:
            crowded = len(self._turned_away) >= _MAX_TURNED_AWAY
            if not crowded:
                self._turned_away.add(connection)
        if crowded:
            _discard(connection)
            return
        threading.Thread(
            target=self._tell_busy,
            args=(connection,),
            name="libremodular-bridge-busy",
            daemon=True,
        ).start()

    def _tell_busy(self, connection):
        """Contrôle le hello comme pour toute connexion, puis répond `busy` à la première requête.
        Rien n'est demandé à l'application : son fil exécute peut-être le script d'un autre."""
        try:
            reader = _LineReader(connection)
            greeting = reader.read_line(time.monotonic() + self._hello_timeout)
            if greeting is None or not self._hello_is_valid(greeting):
                return
            _send(connection, self._greeting(self._app_version))
            line = reader.read_line(time.monotonic() + self._hello_timeout)
            request = None if line is None else _parse_object(line)
            if request is not None:
                _send(connection, {"id": request.get("id"), "ok": False, "busy": True})
        except OSError:
            pass
        finally:
            _discard(connection)
            with self._lock:
                self._turned_away.discard(connection)

    def _serve(self, connection):
        try:
            self._converse(connection)
        except OSError:
            pass
        except Exception as error:
            _say("LMM bridge: connection ended on %s" % type(error).__name__)
        finally:
            # Fermée sous le verrou : un client qui voit la fermeture et se reconnecte aussitôt trouve la place libre.
            with self._lock:
                _discard(connection)
                if self._active is connection:
                    self._active = None

    def _current_version(self):
        """La version de l'application. Une fois connue, elle est gardée ; jusque-là chaque appel redemande
        à l'adaptateur, là où l'adaptateur exécute les appels de l'application, pour qu'un pont démarré
        avant son application rapporte la version dès que l'application est là. Une connexion est servie
        à la fois, donc deux fils ne demandent jamais en même temps."""
        if self._app_version == UNKNOWN_VERSION:
            self._app_version = _version_of(self._adapter, on_main=True)
        return self._app_version

    def _hello_is_valid(self, line):
        greeting = _parse_object(line)
        if greeting is None or greeting.get("type") != "hello":
            return False
        protocol = greeting.get("protocol")
        if type(protocol) is not int or protocol != PROTOCOL_VERSION:
            return False
        given = greeting.get("token")
        if not isinstance(given, str):
            return False
        try:
            given = given.encode("utf-8")
        except UnicodeError:
            return False
        return hmac.compare_digest(given, self._token)

    def _greeting(self, app_version):
        return {
            "type": "hello",
            "ok": True,
            "protocol": PROTOCOL_VERSION,
            "app": self._app,
            "app_version": app_version,
            "bridge_version": BRIDGE_VERSION,
        }

    def _converse(self, connection):
        reader = _LineReader(connection)
        first = reader.read_line(time.monotonic() + self._hello_timeout)
        if first is None or not self._hello_is_valid(first):
            return
        connection.settimeout(None)
        _send(connection, self._greeting(self._current_version()))
        while not self._stop.is_set():
            line = reader.read_line(None)
            if line is None:
                return
            request = _parse_object(line)
            if request is None:
                return
            answer = self._answer(request)
            answer["id"] = request.get("id")
            _send(connection, answer)

    def _answer(self, request):
        kind = request.get("type")
        if kind == "ping":
            return {"ok": True}
        if kind == "execute":
            return self._execute(request)
        if kind == "state":
            return self._state(request)
        return _failure("UnknownRequest", "unknown request type")

    def _unknown_family(self, request):
        """L'échec à répondre quand cet adaptateur sert des familles et que la requête n'en nomme aucune,
        avant qu'aucune ligne de l'adaptateur ne s'exécute ; None sinon."""
        if self._families is None:
            return None
        family = request.get("family")
        if isinstance(family, str) and family in self._families:
            return None
        return _failure(
            "UnknownFamily",
            "the request must name one of the families of this bridge: %s"
            % ", ".join(self._families),
        )

    def _family_arguments(self, request):
        """Ce qu'un adaptateur qui sert des familles reçoit après ses arguments habituels : la famille de
        la requête. Rien pour les autres, qui ne voient jamais le champ."""
        if self._families is None:
            return ()
        return (request["family"],)

    def _execute(self, request):
        script = request.get("script")
        work_dir = request.get("work_dir")
        shared_dir = request.get("shared_dir")
        if shared_dir is not None and not isinstance(shared_dir, str):
            return _failure("InvalidRequest", "shared_dir must be text when it is given")
        if not isinstance(script, str) or not isinstance(work_dir, str):
            return _failure(
                "InvalidRequest", "an execute request needs a script and a work_dir as text"
            )
        unknown = self._unknown_family(request)
        if unknown is not None:
            unknown.update({"stdout": "", "stderr": "", "result": None})
            return unknown
        extra = self._family_arguments(request)
        started = time.monotonic()
        adapter = self._adapter
        try:
            answer = adapter.run_on_main(
                lambda: _run_script(adapter, script, work_dir, extra, shared_dir)
            )
        except Exception as error:
            answer = _failure(
                type(error).__name__,
                _text_of(error),
                "".join(traceback.format_exception(type(error), error, error.__traceback__)),
            )
            answer.update({"stdout": "", "stderr": "", "result": None})
        if not isinstance(answer, dict):
            answer = _failure("BridgeError", "the adapter did not hand back the outcome")
            answer.update({"stdout": "", "stderr": "", "result": None})
        answer["duration_ms"] = int((time.monotonic() - started) * 1000)
        return answer

    def _state(self, request):
        capture_path = request.get("capture_path")
        if capture_path is not None and not isinstance(capture_path, str):
            return _failure("InvalidRequest", "capture_path must be text or null")
        unknown = self._unknown_family(request)
        if unknown is not None:
            return unknown
        extra = self._family_arguments(request)
        adapter = self._adapter
        warnings = []
        state = {}
        try:
            reported = adapter.run_on_main(lambda: adapter.state(*extra))
            if not isinstance(reported, dict):
                raise TypeError("the adapter returned a %s" % type(reported).__name__)
            state = _json_copy(reported)
        except Exception as error:
            # Le type et le message seulement : une trace d'appels décrirait le pont, pas le document.
            warnings.append("state unavailable: %s: %s" % (type(error).__name__, _text_of(error)))
        # Après l'état, qui a pu attendre que l'application soit là.
        if self._current_version() == UNKNOWN_VERSION:
            warnings.insert(
                0, "the %s scripting API cannot be imported in this process" % self._app
            )
        screenshot = None
        if capture_path:
            try:
                written = adapter.run_on_main(
                    lambda: _with_private_umask(adapter.screenshot, capture_path, *extra)
                )
                # Un travail long, rendu par l'adaptateur, s'exécute ici, hors du fil de l'application.
                if callable(written):
                    written = _with_private_umask(written)
            except Exception as error:
                warnings.append(
                    "screenshot unavailable: %s: %s" % (type(error).__name__, _text_of(error))
                )
            else:
                if written is True:
                    screenshot = capture_path
        return {"ok": True, "state": state, "screenshot": screenshot, "warnings": warnings}


# --------------------------------------------------------------------------
# Démarrer et arrêter
# --------------------------------------------------------------------------

_registry_lock = threading.Lock()
_running = None


def _say(line):
    """Écrit une ligne sur le flux d'erreur du processus, et sur le flux d'erreur courant quand une
    application l'a redirigé vers une console."""
    streams = []
    for stream in (sys.__stderr__, sys.stderr):
        if stream is not None and all(stream is not seen for seen in streams):
            streams.append(stream)
    for stream in streams:
        try:
            stream.write(line + "\n")
            stream.flush()
        except Exception:
            pass


def _check_port(port):
    if type(port) is not int or not 0 <= port <= 65535:
        raise BridgeError("the port must be a number between 0 and 65535")
    return port


def start(adapter, port, token_path, hello_timeout=HELLO_TIMEOUT_S):
    """Démarre le pont dans un fil d'arrière-plan et rend le port sur lequel il écoute.

    `port` 0 laisse le système choisir un port libre. `hello_timeout` est le temps dont dispose une
    nouvelle connexion pour envoyer sa première ligne ; seuls les tests le changent.
    """
    global _running
    _check_port(port)
    with _registry_lock:
        if _running is not None:
            raise BridgeError("a bridge is already running in this process; call stop() first")
        token = _read_token(token_path)
        bridge = _Bridge(adapter, port, token, float(hello_timeout))
        _running = bridge
    bridge.begin()
    _say("LMM bridge listening on %s:%d" % (LISTEN_ADDRESS, bridge.port))
    return bridge.port


def stop():
    """Cesse d'écouter et ferme la connexion. Un script encore en cours se termine de lui-même ;
    l'application elle-même n'est jamais touchée."""
    global _running
    with _registry_lock:
        bridge, _running = _running, None
    if bridge is not None:
        bridge.close()


def serve_main_thread(seconds=None):
    """Cède le fil appelant à l'application tant que le pont tourne. Un fichier de démarrage sans
    interface l'appelle à la place de sa boucle d'attente : seul le fil principal peut exécuter
    certains appels de l'application, un opérateur de rendu par exemple. Rend la main à l'arrêt du
    pont, après `seconds` s'il est donné, ou sur Ctrl+C."""
    bridge = _running
    if bridge is None:
        raise BridgeError("no bridge is running in this process; start it first")
    deadline = None if seconds is None else time.monotonic() + seconds

    def finished():
        return bridge._stop.is_set() or (deadline is not None and time.monotonic() >= deadline)

    serve = getattr(bridge._adapter, "serve_main_thread", None)
    try:
        if serve is not None:
            serve(finished)
        else:
            while not finished():
                time.sleep(_ACCEPT_POLL_S)
    except KeyboardInterrupt:
        pass


def _port_from_environment(text, default_port):
    if text is None or text == "":
        return default_port
    if len(text) > 5 or any(character not in "0123456789" for character in text):
        raise BridgeError("LIBREMODULAR_BRIDGE_PORT must be a port number")
    return _check_port(int(text))


def _default_token_path(environment):
    if os.name == "nt":
        local = environment.get("LOCALAPPDATA", "")
        if not os.path.isabs(local):
            raise BridgeError(
                "cannot locate the token: set LIBREMODULAR_TOKEN_PATH or LOCALAPPDATA"
            )
        return os.path.join(local, "libremodular-mcp", "config", "token")
    base = environment.get("XDG_CONFIG_HOME", "")
    if not os.path.isabs(base):
        home = environment.get("HOME", "")
        if not os.path.isabs(home):
            raise BridgeError(
                "cannot locate the token: set LIBREMODULAR_TOKEN_PATH or HOME"
            )
        base = os.path.join(home, ".config")
    return os.path.join(base, "libremodular-mcp", "token")


def _running_as_program():
    """Vrai quand ce fichier est le programme que Python a été prié d'exécuter, faux quand son texte
    a été exécuté dans la console d'une application."""
    own = _running_as_program.__code__.co_filename
    program = sys.argv[0] if sys.argv else ""
    if not program or own.startswith("<"):
        return False
    try:
        return os.path.samefile(own, program)
    except OSError:
        return False


def launch(adapter, default_port):
    """Démarre le pont avec le port et le chemin du jeton donnés par l'environnement.

    Dans une application cela rend aussitôt et le pont sert en arrière-plan ; exécuté comme
    programme, il sert jusqu'à l'arrêt du processus.
    """
    environment = os.environ
    port = _port_from_environment(environment.get("LIBREMODULAR_BRIDGE_PORT"), default_port)
    token_path = environment.get("LIBREMODULAR_TOKEN_PATH") or _default_token_path(environment)
    port = start(adapter, port, token_path)
    if _running_as_program():
        try:
            while True:
                time.sleep(3600)
        except KeyboardInterrupt:
            pass
        finally:
            stop()
    return port

# --- adaptateur : bridges/adapters/jack.py -----------------------------------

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

# --- point d'entrée, posé par scripts/build_bridges.py -----------------------

launch(ADAPTER(), DEFAULT_PORT)
