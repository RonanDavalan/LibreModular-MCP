# Hydrogen engine

**Status: tried with Hydrogen 1.2.2 (Debian 13), driven by the Hub over MCP on stdio.**
The answer to `get_state("hub")`, a four-beat drum pattern at 120 beats per minute written with an installed kit and rendered to a WAV
file, the measure of that file read by the Hub and by a calculation of its own, fourteen songs and settings refused with their reason (a missing
sample among them), a sample written by the script and one in a declared directory, a script that fails, three minutes of music, and attempts to
read the token and a file of the home directory, to reach a sound server and to write outside the declared directories were observed through the Hub. It is not available on
Windows.

Engine documentation is written in English only: its readers are mostly models, and keeping it in
several languages takes resources better spent on the engines.

## What it does

The script writes a Hydrogen song, an XML `.h2song` file, to `LMM_DOCUMENT` (`current.h2song` in the work
directory of the engine). `render()` turns that song into `LMM_SHARED_DIR/hydrogen.wav` with `/usr/bin/h2cli` and
returns the measure of the file. A model cannot listen: the measure (duration, peak, mean level, samples at full scale) is what it can
report, and it never says that a piece sounds good.

## Configuration

```toml
[apps.hydrogen]
enabled = true
mode = "cli"

[security]
read_roots = ["/home/alice/samples"]
extra_write_roots = ["/home/alice/exports"]
```

Both lists are empty by default. What to adapt: the two directories are yours; `read_roots` is only needed for samples you keep
outside the system kits.

`bubblewrap` and the Debian package `hydrogen` must be installed (`sudo apt install bubblewrap hydrogen`); the packages of
the Hub depend on `bubblewrap`, not on the engine. `libremodular-mcp engines` says which engines find their program.

## What a script sees

| Content | Access |
|---|---|
| `/usr`, with `h2cli` and the drum kits of `/usr/share/hydrogen/data/drumkits` | Read |
| The work directory, `LMM_WORK_DIR`, and the exchange directory, `LMM_SHARED_DIR` | Read and write |
| The directories of `read_roots` | Read |
| The directories of `extra_write_roots` | Read and write |
| A home directory at the usual path, and `/tmp` | Empty at the start of each script, in memory, gone at the end |
| The token, the configuration and the audit journal of the Hub | None, even under a declared directory |
| The network, local sockets of the machine and every sound server | None |

The drum kits of your own home directory are not visible. Everything else does not exist inside the sandbox. A mounted file keeps its
real path.

The script receives, besides the standard library:

- `LMM_DOCUMENT`, `LMM_WORK_DIR` and `LMM_SHARED_DIR`, in the environment;
- `render(rate=44100, bits=16, timeout=20)`, which renders the song and returns its measure;
- `RenderError`, the exception that `render` raises.

## The song

A song is an XML file. The first script finds an empty one: tempo 120, no instrument, no pattern, an empty sequence. A script can write the
whole file each time, as the example does, or change the one it finds; after a script that left the file unreadable, write a whole song.

- An **instrument** plays samples. Copy one `<instrument>` element from
  `/usr/share/hydrogen/data/drumkits/<kit>/drumkit.xml` into `<instrumentList>`, give it a `<id>` that is unused in the song, and add
  `<drumkit>` with the name of the kit and `<drumkitLookup>2</drumkitLookup>`. The tags of a kit file carry an XML namespace: remove it
  before you copy, or `ElementTree` writes `ns0:` prefixes that Hydrogen does not read. A sample you wrote yourself is named by its absolute
  path in `<filename>`, with an empty `<drumkit>`.
- A **pattern** has a `<name>`, a `<size>` in ticks (48 ticks per beat: 192 for four beats), a `<denominator>` and a `<noteList>`. A `<note>` has a
  `<position>` in ticks, a `<velocity>` from 0 to 1, the `<instrument>` it plays (an id) and the other fields of the example. `<pan>` runs from
  -1 (left channel only) to 1 (right channel only), 0 is the centre: at 0.5 the left channel is halved and the right one keeps its level.
  `<leadlag>` runs from -1 to 1 and moves the note in time: at 120 beats per minute, -1 plays it 0.045 s earlier, 0.5 plays it 0.026 s later and 1
  plays it 0.045 s later.
- The **sequence**, `<patternSequence>`, is a list of `<group>`; each group holds the `<patternID>` (a pattern name) that play together, and the
  groups play one after the other. A song plays only what the sequence names.
- `<bpm>` is the tempo. The length of the render is the length of the sequence.

`get_state("hydrogen")` gives the song as it is: `name`, `bpm`, `instruments` (`id`, `name`, `kit`), `patterns` (`name`, `size`, `notes`),
`sequence`, and `kits`, every installed kit with the `id` and the `name` of its instruments. Before the first script there is no document yet,
and the state says so; run any script, even an empty one, to create it.

## A four-beat pattern

Kick and snare on the beats, a closed hi-hat on every eighth note, with the kit `GMRockKit`:

```python
import json
import os
import xml.etree.ElementTree as ET

KIT = "GMRockKit"
TICKS = 48  # positions per beat

# The kit file has an XML namespace: drop it before copying instruments into the song.
kit = ET.parse("/usr/share/hydrogen/data/drumkits/%s/drumkit.xml" % KIT).getroot()
for node in kit.iter():
    node.tag = node.tag.rpartition("}")[2]

# The whole song is written each time, so the script can be played again to correct it.
song = ET.fromstring("""<song><version>1.2.2</version><bpm>120</bpm><volume>0.5</volume>
<name>four beats</name><loopEnabled>false</loopEnabled><mode>song</mode>
<componentList><drumkitComponent><id>0</id><name>Main</name><volume>1</volume>
</drumkitComponent></componentList>
<instrumentList /><patternList /><virtualPatternList /><patternSequence /></song>""")

voices = {}
for index, name in enumerate(("Kick", "Snare", "Hat Closed")):
    instrument = next(i for i in kit.iter("instrument") if i.findtext("name") == name)
    instrument.find("id").text = str(index)
    ET.SubElement(instrument, "drumkit").text = KIT
    ET.SubElement(instrument, "drumkitLookup").text = "2"
    song.find("instrumentList").append(instrument)
    voices[name] = index


def note(position, instrument, velocity):
    node = ET.Element("note")
    for tag, value in (("position", position), ("leadlag", 0), ("velocity", velocity), ("pan", 0),
                       ("pitch", 0), ("probability", 1), ("key", "C0"), ("length", -1),
                       ("instrument", instrument), ("note_off", "false")):
        ET.SubElement(node, tag).text = str(value)
    return node


pattern = ET.SubElement(song.find("patternList"), "pattern")
for tag, value in (("name", "beat"), ("category", ""), ("size", 4 * TICKS), ("denominator", 4)):
    ET.SubElement(pattern, tag).text = str(value)
notes = ET.SubElement(pattern, "noteList")
for beat in range(4):
    notes.append(note(beat * TICKS, voices["Kick" if beat % 2 == 0 else "Snare"], 0.9))
for step in range(8):
    notes.append(note(step * TICKS // 2, voices["Hat Closed"], 0.5))
ET.SubElement(ET.SubElement(song.find("patternSequence"), "group"), "patternID").text = "beat"

ET.indent(song)
ET.ElementTree(song).write(os.environ["LMM_DOCUMENT"], encoding="UTF-8", xml_declaration=True)
print("LMM_RESULT: " + json.dumps(render()))
```

It writes `hydrogen.wav` in the exchange directory: 2.349 seconds, 44 100 Hz, 16 bits, two channels. The pattern lasts two seconds at 120 beats
per minute; Hydrogen renders a little past the end of the sequence, here 0.349 s, and `duration_s` counts it.

## The measure

`render()` returns, and `get_state("hydrogen")` gives under `render` for the file as it is now:

| Key | Meaning |
|---|---|
| `path` | The WAV file: `LMM_SHARED_DIR/hydrogen.wav`, replaced by the next render |
| `duration_s`, `sample_rate`, `bits` | Length, frequency and sample size |
| `channels` | One object per channel: `peak_dbfs`, `rms_dbfs` (decibels below full scale, `null` for a channel that is exactly silent) and `full_scale_samples` (the samples at full scale, which clip) |
| `stale` | `true` when the song changed after the render: render again before you trust the numbers |

`render` is `null` before the first render. The measure reads PCM files only, which is what `render` writes.

## What goes wrong

`render()` checks the song before it starts Hydrogen, because Hydrogen ends with code 0 and writes a silent file when a song cannot be read,
has no pattern, or names a sample that does not exist. It raises `RenderError`, whose message says what is wrong, for:

- a file that is missing, empty, not well-formed XML, or that declares XML entities, or an element in an XML namespace (the tags of a kit file copied as
  they are: Hydrogen ends with code 0 and a silent file for `ns0:instrument`);
- a missing or invalid `<bpm>`, a song without a pattern, a sequence that is empty or names a pattern the song does not define, patterns that hold no
  note;
- a note that plays an instrument the song does not define, an instrument that is played and has no sample layer;
- a kit that is not installed (the message lists the installed ones), a sample that does not exist (the message names the sample, the instrument and
  the path), a sample with a relative name and no kit;
- a `rate` or `bits` out of range, an `h2cli` that ends with a non-zero code or does not end within `timeout` seconds.

A render that fails leaves the previous `hydrogen.wav` alone. Lines starting with `(E)` that Hydrogen prints during a good render do not mean a failure.

Hydrogen renders three minutes of this pattern in about three seconds, the call included, so an ordinary song fits in the time of a call.
A song with many instruments and layers, or a long one, can take longer than the 30 seconds a call waits by default: run it with
`background: true`.

## The answer

`status` is `ok` when the script ends without an exception. `artifacts` lists the files the call created or changed in the work and exchange
directories, with `path`, `size` and `type`: the song (`current.h2song`), `hydrogen.wav` (`audio/wav`) and `render.json`, which says which song the
render was made from. An error shows the trace of the script: its line numbers are your lines.

The script guard of the Hub does not apply here: the sandbox replaces it, and the audit journal records `"guard": "isolated"`.

## Limits

| Limit | Value |
|---|---|
| Wall-clock time | `default_timeout_s` (30 s by default); every process of the sandbox is then killed, and the answer is `timeout`. A background job runs for at most `background_timeout_s` (3600 s by default) instead. |
| `RLIMIT_CPU` | The same number of seconds, per process; for a background job, its seconds multiplied by the number of processors |
| `RLIMIT_AS` (address space) | 2 GiB per process |
| `RLIMIT_NOFILE` | 256 open files |
| `RLIMIT_CORE` | 0: no core dump |
| Processes and threads at once | 256 |
| Home directory, `/tmp` and `/dev/shm` | 256 MiB each |
| Output | `max_output_bytes` per stream; the rest is read and dropped |

Nothing outlives the call: every process started by a script ends with it, and with the Hub.

## What does not work inside the sandbox

- Playing the song: there is no sound server and no sound card, the engine only writes files.
- MIDI input and output, the OSC server of Hydrogen, JACK, the graphical interface.
- The drum kits of your home directory, and any network access.

Hydrogen opens a UDP port for its OSC server whatever its settings; inside the sandbox it has no network, so nothing can reach it.

## When the engine answers `unavailable`

`bubblewrap` missing or older than 0.8, user namespaces forbidden by the distribution or by a container, the Hub running as `root`,
`/usr/bin/h2cli`, `/usr/share/hydrogen/data` or `/usr/bin/python3` missing, a declared write directory that holds a symbolic link on the way to
another declared directory or to the Hub's configuration, or Windows. No script then runs, and no setting runs the engine outside the sandbox.
