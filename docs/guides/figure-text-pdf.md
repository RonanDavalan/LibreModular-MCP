# A figure, a text, a PDF, and a look at its pages

**Status: tried with Asymptote 3.02, Pandoc 3.1.11.1 and XeTeX (TeX Live 2025/dev, Debian 13), driven by the Hub over MCP on stdio: the
blocks of this guide, run as written in a new directory.** Linux only.

A model draws a figure, assembles a report around it, **reads the pages of the PDF**, and corrects what is wrong. Three engines do it, and
nothing new is needed: `asymptote` draws, `bash` runs Pandoc, `pdf` turns each page into an image.

The point of the last step: the script that builds the report ends with `ok` even when a page is wrong. Only the page shows it.

## Install

```console
$ sudo apt install bubblewrap asymptote ghostscript texlive-latex-base texlive-latex-recommended texlive-xetex lmodern pandoc python3-pypdf poppler-utils
```

## Configure

Add to `config.toml` of the Hub:

```toml
[apps.asymptote]
enabled = true
mode = "cli"

[apps.bash]
enabled = true
mode = "cli"

[apps.pdf]
enabled = true
mode = "cli"

[security]
read_roots = ["/etc/texmf", "/var/lib/texmf", "/etc/fonts", "/var/cache/fontconfig", "/etc/paperspecs"]
```

`read_roots` is what lets Pandoc run LaTeX in the sandbox of `bash`: that sandbox reads the programs under `/usr`, but not the configuration
of TeX, its format files, nor the paper sizes. Without them, XeLaTeX answers that it cannot find `xelatex.fmt`, and the PDF writer that it
does not know the paper format. The list opens those five paths for reading, to every engine of the `cli` mode. If `security` already has a
`read_roots`, add the five paths to it.

## 1. Draw the figure

`execute_script` with `target_app` `asymptote`:

```asymptote
size(360, 200, IgnoreAspect);
import graph;
real f(real t) { return exp(-t/3) * cos(2t); }
draw(graph(f, 0, 10, n = 400), rgb(0.11, 0.31, 0.85) + 1.2bp, "displacement");
xaxis("$t$ (s)", BottomTop, LeftTicks);
yaxis("$x$", LeftRight, RightTicks);
```

The drawing is now `asymptote.pdf` in the exchange directory, `LMM_SHARED_DIR`, which the three engines read.

## 2. Assemble the text

`execute_script` with `target_app` `bash`. The script writes the report next to the figure and builds the PDF. The quotes of `<<'EOF'` keep the
`$` of the formulas as they are.

````bash
set -euo pipefail
cd "$LMM_SHARED_DIR"
cat > report.md <<'EOF'
---
title: A damped oscillator
---

The displacement follows $x(t) = e^{-t/3} \cos 2t$. It is drawn below.

![Displacement over ten seconds.](asymptote.pdf){width=80%}

The samples were computed like this:

```python
samples = [(t / 40, math.exp(-t / 120) * math.cos(t / 20)) for t in range(401)]  # (time in seconds, displacement), forty per second
```
EOF
pandoc report.md --pdf-engine=xelatex -o report.pdf
````

The answer is `ok`, and `artifacts` lists `report.pdf`.

## 3. Read the pages

The `pdf` engine works on its own copy, named `LMM_DOCUMENT`. `execute_script` with `target_app` `pdf`:

```python
import os
import shutil

shutil.copyfile(os.path.join(os.environ["LMM_SHARED_DIR"], "report.pdf"), os.environ["LMM_DOCUMENT"])
```

Then call `get_state("pdf")`. `state.pages` gives each page with its size in points, an `image` (a PNG of the page) and its words with their
boxes. **Open the image**, and check what you expected to see: the title, the formula, the figure inside the margins, the code.

Here the line of code runs past the right edge of the paper: its end is on no page. LaTeX does not break a line of a code block, and Pandoc
says nothing about it.

## 4. Correct, and look again

Correct only what is wrong: break the line. `execute_script` with `target_app` `bash`:

```bash
set -euo pipefail
cd "$LMM_SHARED_DIR"
sed -i 's|^samples = .*|samples = [(t / 40, math.exp(-t / 120) * math.cos(t / 20))\n           for t in range(401)]\n# (time in seconds, displacement), forty per second|' report.md
pandoc report.md --pdf-engine=xelatex -o report.pdf
```

Then run the script of step 3 again, since `pdf` still holds the old copy, and call `get_state("pdf")`: every line now ends inside the page.

## Another fault a page shows

- **A character the font does not have** (a Greek letter or `≈` typed in the prose) leaves a blank. Pandoc prints a `Missing character`
  warning in `stderr`, but the status stays `ok`. Write the formula in LaTeX (`$\theta \approx 2$`), or pass `-V mainfont="DejaVu Serif"`.