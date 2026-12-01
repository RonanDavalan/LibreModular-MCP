# Ce que les moteurs du son partagent : la mesure d'un rendu et la trace qui dit si le document a changé
# depuis. Le Hub met ce texte devant l'amorce : il ne fait que définir, et chaque import attend l'appel.
#
# Un modèle n'écoute pas : il lit la durée, la crête, le niveau moyen et les échantillons à pleine
# échelle de chaque canal. La mesure ne lit que du PCM, par les modules `wave` et `array`.

BLOCK = 65536


def decibels(value, full_scale):
    """Le niveau en dBFS, ou rien pour un silence exact."""
    import math

    return round(20 * math.log10(value / full_scale), 2) if value else None


def measure(path):
    """La mesure du fichier WAV `path` tel qu'il est : chemin, durée, fréquence, profondeur et, par canal,
    `peak_dbfs`, `rms_dbfs` et `full_scale_samples`."""
    import array
    import math
    import sys
    import wave

    try:
        with wave.open(path, "rb") as sound:
            channels, width, rate = sound.getnchannels(), sound.getsampwidth(), sound.getframerate()
            if width not in (2, 3, 4):
                raise ValueError("a sample of %d bytes is not read: renders are 16, 24 or 32 bits PCM" % width)
            peaks, squares, full, frames = [0] * channels, [0] * channels, [0] * channels, 0
            limit = (1 << (8 * width - 1)) - 1
            while True:
                block = sound.readframes(BLOCK)
                if not block:
                    break
                if width == 3:
                    values = [int.from_bytes(block[i:i + 3], "little", signed=True) for i in range(0, len(block), 3)]
                else:
                    values = array.array("h" if width == 2 else "i", block)
                    if sys.byteorder == "big":
                        values.byteswap()
                frames += len(values) // channels
                for channel in range(channels):
                    voice = values[channel::channels]
                    if not len(voice):
                        continue
                    peaks[channel] = max(peaks[channel], max(voice), -min(voice))
                    squares[channel] += sum(value * value for value in voice)
                    full[channel] += voice.count(limit) + voice.count(-limit - 1)
    except (OSError, EOFError, wave.Error) as error:
        raise ValueError("%s is not a PCM WAV file that can be read: %s" % (path, error)) from None
    scale = 1 << (8 * width - 1)
    return {
        "path": path,
        "duration_s": round(frames / rate, 3),
        "sample_rate": rate,
        "bits": 8 * width,
        "channels": [
            {
                "peak_dbfs": decibels(peaks[channel], scale),
                "rms_dbfs": decibels(math.sqrt(squares[channel] / frames) if frames else 0, scale),
                "full_scale_samples": full[channel],
            }
            for channel in range(channels)
        ],
    }


def fingerprint(path):
    """L'empreinte du document : ce qui dit qu'un rendu est celui du document d'aujourd'hui."""
    import hashlib

    with open(path, "rb") as handle:
        return hashlib.sha256(handle.read()).hexdigest()


def record_render(record, document):
    """Écrit, à côté du document, l'empreinte du document que le rendu vient de lire."""
    import json
    import os

    temporary = record + ".new"
    with open(temporary, "w", encoding="utf-8") as out:
        json.dump({"document_sha256": fingerprint(document)}, out)
    os.replace(temporary, record)


def last_render(sound, record, document):
    """La mesure du dernier rendu, avec `stale` vrai quand le document a changé depuis ; rien avant le
    premier rendu."""
    import json
    import os

    if not os.path.isfile(sound):
        return None
    measured = measure(sound)
    try:
        with open(record, encoding="utf-8") as handle:
            rendered = json.load(handle).get("document_sha256")
    except (OSError, ValueError):
        rendered = None
    measured["stale"] = rendered != fingerprint(document)
    return measured
