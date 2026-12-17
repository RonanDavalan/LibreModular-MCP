# LaTeX engine

**Status: tried with pdfTeX 3.141592653-2.6-1.40.26 (TeX Live 2025 packages of Debian 13), driven by the Hub over MCP on stdio.** The answer to
`get_state` before any script, the document of this guide with a figure drawn by the `asymptote` engine, read again by the `pdf` engine and
looked at as an image, documents that ask for several passes, a document of 200 pages, a missing brace, an unknown command, a missing package, a
missing font, a document that asks for a shell escape and one that never ends, and attempts to start a program, to read the token and a file of the
home directory, to write outside the declared directories and to reach the network were observed through the Hub. It is not available on Windows.

Engine documentation is written in English only: its readers are mostly models, and keeping it in
several languages takes resources better spent on the engines.

## What it does

The Hub composes each document with `/usr/bin/pdflatex`, inside a sandbox and through a short script of `/usr/bin/python3`, as many times as LaTeX asks for it (four at most: a table of contents or a
cross-reference needs two). The PDF is `LMM_SHARED_DIR/latex.pdf`, the whole log of the last pass is `latex.log`, and Ghostscript draws the pages
as `latex.png` (`latex-1.png`, `latex-2.png`... from two pages on, the first 30 pages only). Each call replaces these files; a failed call leaves the
previous ones.

Texmaker is only an editor: it opens the same `.tex` file and starts the same chain of commands, which is what this engine runs. The Hub neither
drives nor packages Texmaker, and the document you write here opens in it unchanged.

## Configuration

```toml
[apps.latex]
enabled = true
mode = "cli"

[security]
read_roots = ["/home/alice/figures"]
```

The list is empty by default. What to adapt: the directory is yours; `read_roots` is only needed for figures and data you keep outside the exchange
directory.

`bubblewrap` and the Debian packages `python3`, `texlive-latex-base`, `texlive-latex-recommended`, `texlive-fonts-recommended` and `ghostscript` must be
installed (`sudo apt install bubblewrap python3 texlive-latex-base texlive-latex-recommended texlive-fonts-recommended ghostscript`). A document composes only with
the packages that are installed: the first one that is missing stops it with `File 'name.sty' not found`, and the operator installs the TeX Live
package that carries it. These four packages carry, among others, `amsmath`, `amssymb`, `graphicx`, `hyperref`, `geometry`, `tabularx`, `longtable`,
`booktabs`, `xcolor`, `caption`, `listings`, `mathtools`, `microtype`, `babel`, `natbib` and the fonts of Latin Modern, Palatino, Times and Charter. `multirow`, `enumitem`,
`titlesec` and `wrapfig` are in `texlive-latex-extra`, TikZ and `pgfplots` in `texlive-pictures`, `siunitx` and `algorithm2e` in `texlive-science`,
`biblatex` in `texlive-bibtex-extra`. `libremodular-mcp engines` says which engines find their program.

## What a script sees

| Content | Access |
|---|---|
| `/usr` with TeX Live, `/etc/texmf`, `/var/lib/texmf` and the configuration of Ghostscript | Read |
| The work directory, `LMM_WORK_DIR`, and the exchange directory, `LMM_SHARED_DIR` | Read and write |
| The directories of `read_roots` | Read |
| The directories of `extra_write_roots` | Read and write |
| A home directory at the usual path, and `/tmp` | Empty at the start of each script, in memory, gone at the end |
| The token, the configuration and the audit journal of the Hub | None, even under a declared directory |
| The network, local sockets of the machine and the display | None |

Two rules of TeX add to the sandbox. TeX opens for writing only a file of the current directory, or of a subfolder that exists, under a name that
does not start with a dot, and never one outside: `\openout` of `../a.txt`, of `/tmp/a.txt` or of `.a.txt` is refused. And no program is started:
the shell escape is off whatever the document says.

## Writing a script

The script is a whole document. The exchange directory is the folder `shared/` of the document: a figure that another engine drew is
`\includegraphics{shared/asymptote.pdf}`, and a file it wrote is `\input{shared/table.tex}`. A PDF figure stays sharp at any size; a PNG is for a
picture. Look at the figure in the image of the page before you say that it is placed.

Draw the figure with the `asymptote` engine:

```asymptote
size(240, 140, IgnoreAspect);
import graph;
real f(real x) { return sin(x); }
fill(graph(f, 0, pi) -- (pi, 0) -- (0, 0) -- cycle, rgb(0.99, 0.93, 0.76));
draw(graph(f, 0, 2pi), rgb(0.11, 0.31, 0.85) + 1.2bp);
xaxis("$x$", BottomTop, LeftTicks);
yaxis("$\sin x$", LeftRight, RightTicks);
```

Then compose the document with the `latex` engine:

```latex
\documentclass[a4paper,11pt]{article}
\usepackage[utf8]{inputenc}
\usepackage[T1]{fontenc}
\usepackage{lmodern,amsmath,booktabs,graphicx,geometry}
\geometry{margin=25mm}
\title{A note composed by a script}
\author{The LibreModular-MCP Hub}
\date{}
\begin{document}
\maketitle
\section{An equation}
The area under the first arch of the sine is
\begin{equation}
  \int_0^{\pi} \sin x\,dx = 2. \label{eq:area}
\end{equation}
Equation~\ref{eq:area} is drawn in Figure~\ref{fig:sine}.
\begin{figure}[ht]
  \centering
  \includegraphics[width=0.7\textwidth]{shared/asymptote.pdf}
  \caption{One period of the sine, with its first arch filled.}\label{fig:sine}
\end{figure}
\section{A table}
\begin{table}[ht]
  \centering
  \begin{tabular}{lrr}
    \toprule
    Value & $x$ & $\sin x$ \\
    \midrule
    One   & 0.00 & 0.00 \\
    Two   & 1.57 & 1.00 \\
    Three & 3.14 & 0.00 \\
    \bottomrule
  \end{tabular}
  \caption{Three values.}
\end{table}
\LMMprint{LMM_RESULT: {"text_width_pt": "\the\textwidth"}}
\end{document}
```

`\LMMprint{text}` writes a line to the standard output of the call, expanded: `\LMMprint{\the\textwidth}` measures what TeX knows, such as
a width, a length or a counter, and a last line `LMM_RESULT: ` followed by JSON is the result of the call. A document that does not call it prints nothing.

## The state

`get_state("latex")` gives `state.render`: `null` before the first file, then `path`, `pages` and `size_bytes` of the PDF written last (or `width`,
`height` and `size_bytes` of a PNG), read from the file as it is now, with `changed` true when something else replaced it, or `error`. It gives
`state.document`: `pages` and `passes` of the last composition, and its `warnings`, the first ten of the log (`LaTeX Warning`, `Package ... Warning`,
`Overfull` and `Underfull` boxes, `Missing character`). There is no document to read and no screenshot: open `latex.png`, or read the PDF with the `pdf` engine
(pages, words and their boxes).

## What goes wrong

The answer is `error` when pdfTeX stops, and `stderr` then cites the first error of the log, with its line in your document:

```
./document.tex:7: Undefined control sequence.
l.7 \frobnicate
```

TeX stops at the first error: read it, correct that and nothing else, and send the script again. Three families are said in words after the log:
a file that is not installed (`File 'x.sty' not found`), a request for a shell escape (`minted`, `\write18`, `\input{|command}`, TikZ `external`),
and a package that needs LuaLaTeX or XeLaTeX (`fontspec`, `unicode-math`). None of them can work here. A font that TeX Live does not have is never
made on the fly: choose another (`lmodern`, `mathpazo`, `mathptmx`, `charter`). A missing brace is reported where TeX meets the end of the file,
under `Runaway argument?`: look for the command named in the line that follows.

A document that composes with warnings is `ok` and `stderr` lists them: an `Overfull \hbox` is a line that sticks out of the margin, `Reference ... undefined` a
label that does not exist, `Missing character` a letter the font lacks. A document that puts nothing on a page ends with `pdfTeX wrote no page`.

A bibliography is written by hand with `thebibliography`: `bibtex`, `biber`, `makeindex` and `latexmk` are not run, and a `latexmkrc` written in the
work directory is never read.

## Limits

| Limit | Value |
|---|---|
| Wall-clock time | `default_timeout_s` (30 s by default); every process of the sandbox is then killed, and the answer is `timeout`. A background job runs for at most `background_timeout_s` (3600 s by default) instead. A document that loops (`\def\a{\a}\a`) ends this way. |
| `RLIMIT_CPU` | The seconds of the delay |
| `RLIMIT_AS` (address space) | 2 GiB per process |
| `RLIMIT_NOFILE` | 256 open files |
| `RLIMIT_FSIZE` | 256 MiB per file: a document that writes without end stops there |
| `RLIMIT_CORE` | 0: no core dump |
| Processes and threads at once | 256 |
| Home directory, `/tmp` and `/dev/shm` | 256 MiB each |
| Output | `max_output_bytes` per stream; the rest is read and dropped |

Nothing outlives the call: every process started by a script ends with it, and with the Hub. A document of 200 pages takes a few seconds; run a longer one
with `background: true`.

## What does not work inside the sandbox

- A shell escape of any kind, and every package that needs one (`minted`, `pythontex`, `gnuplottex`, `tikz` with `external`).
- LuaTeX and XeTeX: only pdfTeX composes. Packages that load OpenType fonts by name (`fontspec`) need them.
- `bibtex`, `biber`, `makeindex`, `latexmk`, `dvips`: none is started.
- A font or a package that TeX Live has not installed, and any network address.

## When the engine answers `unavailable`

`/usr/bin/pdflatex` or `/usr/bin/gs` is missing (`sudo apt install texlive-latex-base ghostscript`), or `bubblewrap` is not installed or too old
(version 0.8 or later). `reason` says which.
