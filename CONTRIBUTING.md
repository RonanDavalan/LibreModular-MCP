# Contributing

A change to the Hub or to a bridge is accepted when the commands of the repository's continuous
integration pass on it. They are the ones in `.github/workflows/ci.yml`; run them from the root of
your clone before opening a pull request.

## What you need

- Rust 1.97 or later, with `rustfmt` and `clippy` (`rustup toolchain install 1.97 --profile minimal --component rustfmt --component clippy`).
- A C compiler and linker (on Debian, `sudo apt install build-essential`).
- Python 3.11 or later, for the bridge tests, the bridge generator and the engine documentation.
- `bubblewrap` 0.8 or later and unprivileged user namespaces, for the tests of the process engines.
- `lua5.4` and `gcc`, for the test of the `reaper` engine.

The tests need no GIMP, Krita, Blender, Inkscape or LibreOffice: they run the Hub against test
bridges. The tests that drive a real application are marked `#[ignore]` with their reason and run
on purpose, for example `cargo test --locked --test libreoffice_real -- --ignored --nocapture`.

## The checks

```sh
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo build --release --locked
python3 scripts/build_bridges.py --check
python3 -m unittest discover -s tests/bridges
```

The bridge files in `bridges/generated/` are generated from `bridges/_core.py` and one adapter per
application in `bridges/adapters/`. Edit the core or an adapter, never a generated file, then run
`python3 scripts/build_bridges.py` and commit the result; `--check` fails when the generated files
are out of date.

`CHANGELOG.md` is generated from the titles of the commits by `scripts/generate_changelog.py`: do
not edit it by hand. A commit title that starts with Add, Fix, Document or Test is filed under
Added, Fixed, Documentation or Tests; any other first word files it under Changed.

## Adding an application

Every target the Hub knows is described by one file, `engines/<name>.toml`, embedded in the binary
when it is built. The file gives the name of the target, its family, domain and language, and how it
is reached; the files in `engines/` are the examples, and a key the format does not have is refused.
The accepted
languages are `python`, `bash`, `lua`, `javascript`, `ruby`, `povray`, `openscad`, `dot`, `lilypond`,
`gnuplot`, `asymptote`, `gdscript`, `latex`, `drawio` and `dia`; a language other than `python` needs
`mode = "cli"` without a `[cli.windows]` table, because the script guard reads Python only and nothing
but the sandbox protects such an engine.

- A program that runs once per script (`mode = "cli"`) needs its description and the files the
  description names: a state script and a preview command when the model has to see a document. No
  code of the Hub changes. Its `[cli.sandbox]` table names the system paths it reads and how many
  processes it may hold: every process of such an engine runs in the sandbox. Each process has 2 GiB of address space unless `[cli]
  memory_gib` says otherwise, from 2 to 16 (`engines/ffmpeg.toml`). `engines/inkscape.toml`
  is the example of an engine with a document, `engines/lua.toml` of an interpreter, `engines/graphviz.toml` of a renderer (`family = "renderer"`:
  a script that leaves no file has failed), and
  `tests/engines.rs` runs an engine that exists only as a description. `[cli] usage` is the note
  `get_state` gives the model.
- An engine whose scripts carry personal data sets `private_script = true` in `[cli]`: the audit
  journal then never receives their text, even with `audit_script_text = true`. `engines/pdf.toml`
  is the example.
- An application that stays open (`mode = "tcp"`) needs its description and a bridge on the
  application's side, made from an adapter in `bridges/adapters/`.

After adding or changing a description, run `python3 scripts/generate_engines_doc.py`: it writes
[docs/ENGINES.md](docs/ENGINES.md) from the files of `engines/`, and a test fails while that file is out of date.

Either one comes with its guide in `docs/modules/`. Every claim in a guide comes from a run you made: give the version of the application,
the command that started it and what you did not try.

## Reporting a vulnerability

Do not open a public issue for a vulnerability. [SECURITY.md](SECURITY.md) says how to report it
privately, what is in scope and what to expect.

## Credit

Whoever contributes is credited in [CONTRIBUTORS.md](CONTRIBUTORS.md) with the role actually
played.
