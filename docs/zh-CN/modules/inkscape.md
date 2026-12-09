# Inkscape 模块

**状态：已在 Inkscape 1.4（Debian 13 软件包）中试用，由 Hub 通过 stdio 上的 MCP 驱动。** 在 `PYTHONPATH` 中放入 `/usr/bin/python3`（3.13.5）和 `/usr/share/inkscape/extensions` 之后，下面的示例运行了，并在 141 毫秒内返回了 `{"layers": ["Layer 1", "Notes"]}`；随后 `get_state` 列出了这两个图层和一张 PNG 截图（RGBA，权限 600）；一个抛出异常的脚本返回了它的回溯，行号正确；第二个脚本发现文档保持着第一个脚本留下的样子。那次运行暴露了一个缺陷，现已修复：`import inkex` 会导入 numpy，而在核心很多的机器上，它的 BLAS 库为每个核心启动一个线程，在 2 GiB 地址空间的限制下，这些线程始终无法启动完成（调用在 30 秒后以 `timeout` 结束）。现在这个模块会设置 `OPENBLAS_NUM_THREADS=1` 和 `OMP_NUM_THREADS=1`。

在 Linux 上，这个模块的每个进程都在沙箱中运行。已在装有 bubblewrap 0.12.0 的 Debian 13 上试用：带有两种字体的文档的截图，与同一个 Inkscape 在沙箱之外生成的截图逐字节相同；列出了 157 个系统扩展，`inkex` 从系统中导入，一个系统扩展和 `inkscape` 命令都可以从脚本中运行；主目录中的字体、扩展和 Python 模块，只有在声明了它们的目录之后才会出现。

## 它做什么

Hub 以 `cli` 模式连接 Inkscape：没有桥接程序，也没有长时间运行的进程。每个 `execute_script` 启动一个运行脚本然后结束的 Python 进程；每个 `get_state` 启动一个读取工作文档的 Python 进程，然后运行一次 `inkscape` 来导出截图。在 Linux 上，这些进程中的每一个都在沙箱中运行（见*沙箱*）。

工作文档是 Hub 为 Inkscape 准备的私有工作目录中的 `current.svg`。对单个客户端而言，它位于 `<runtime>/libremodular-mcp/work/inkscape/`；当多个客户端同时运行时，每个客户端各有自己的目录，位于 `<runtime>/libremodular-mcp/workspaces/<name>/work/inkscape/`（见 README 中的*多个客户端同时使用*）。第一个脚本把它创建为私有的（权限 600）空 SVG，其中有一个名为 `Layer 1` 的图层。每个脚本都从这个文件出发，保持上一个脚本留下的样子：脚本之间不保留任何其他东西。如果 `current.svg` 是符号链接、属于另一个用户，或者对组或其他人开放，Hub 拒绝使用它，并回答 `unavailable`。

## 配置

```toml
[apps.inkscape]
enabled = true
mode = "cli"
```

```toml
[security]
read_roots = ["/home/alice/drawings"]
extra_write_roots = ["/home/alice/exports"]
```

两个列表默认都为空，它们向脚本开放目录；需要按您的情况改动：路径是您自己的。

没有端口。这个模块启动的程序在 Hub 启动时就已固定，脚本和配置都不能改变它们：

| 程序 | 路径 |
|---|---|
| Python 解释器 | `/usr/bin/python3` |
| Inkscape 扩展，放在 `PYTHONPATH` 中，使 `import inkex` 能够工作 | `/usr/share/inkscape/extensions` |
| Inkscape，用于获取它的版本和截图 | `/usr/bin/inkscape` |
| bubblewrap，用来构建沙箱（0.8 或更高版本） | `/usr/bin/bwrap` |

在干净的 Debian 13 上，`inkscape` 软件包不会自动带上 `import inkex` 所需的 `python3-tinycss2`：请用 `sudo apt install inkscape python3-tinycss2` 同时安装两者。没有它，导入 `inkex` 的脚本会以 `ModuleNotFoundError: No module named 'tinycss2'` 结束。

## 脚本能看到什么

脚本被写入工作目录中的一个私有文件，从不放在命令行上传递，进程结束后就被删除。命令是一个不经过 shell 的参数列表：`python3 -c <fixed bootstrap> <script file> <limits>`。引导程序先应用下面的限制，然后以名称 `<libremodular>` 编译脚本，所以回溯中的行号就是脚本的行号。

进程在沙箱中、在工作目录里启动，环境恰好是下面这些，Hub 的其他任何东西都没有（尤其绝不包括令牌）：

| 变量 | 值 |
|---|---|
| `PATH`, `HOME`, `LANG`, `LC_ALL` | Hub 的值（当 Hub 有它们时）；`HOME` 是该路径上的一个空目录 |
| `PYTHONPATH` | `/usr/share/inkscape/extensions` |
| `LMM_DOCUMENT` | `current.svg` 的路径 |
| `LMM_WORK_DIR` | 工作目录 |
| `LMM_SHARED_DIR` | 同一个客户端的各个应用共用的目录，用来把文件从一个应用传给另一个应用 |
| `OPENBLAS_NUM_THREADS`, `OMP_NUM_THREADS` | `1`：否则 `inkex` 所导入的 numpy 会为每个核心启动一个线程 |

脚本创建的文件遵循 Hub 的创建掩码 `077`：它们是私有的。因此，用新文件替换 `current.svg` 的脚本，会留下一个下一个脚本可以使用的私有文件；而写出一个其他人可读的文件，则会让 Hub 拒绝它。

## 沙箱

[bubblewrap](https://github.com/containers/bubblewrap) 构建一个命名空间，其中只存在下面这些东西；在它之内还加上了 Landlock（当内核支持时）和一个系统调用过滤器。

| 内容 | 脚本 | 状态和截图 |
|---|---|---|
| `/usr`、字体的配置和缓存、`/etc` 中的少数文件 | 读取 | 读取 |
| 工作目录 | 读取和写入 | 读取和写入 |
| 交换目录 | 读取和写入 | 读取 |
| `read_roots` | 读取 | 读取 |
| `extra_write_roots` | 读取和写入 | 读取 |
| 主目录和 `/tmp` | 空的，在内存中，各 256 MiB | 相同 |
| 令牌、配置和审计日志 | 没有，即使在已声明的目录之下也没有 | 没有 |
| 网络和本地套接字 | 没有 | 没有 |

截图还会得到它所写入的那一个文件。此外什么都不存在：您主目录中的文件、您的字体（`~/.local/share/fonts`）、您的 Inkscape 扩展（`~/.config/inkscape/extensions`）和 `~/.local` 的 Python 包，除非声明了它们的目录，否则都是不可见的；声明之后，主目录中的扩展可以被导入，但 Hub 不会把它们加入 `PYTHONPATH`。根目录本身和内核的文件系统（`/proc`、`/sys`、`/dev`）即使被声明也绝不挂载。您的 Inkscape 的首选项不会被读取。被挂载的文件保持它的真实路径。

Hub 的脚本防护不适用于沙箱中的脚本：审计日志记录 `"guard": "isolated"`。

如果沙箱无法建立（缺少 `bwrap` 或其版本低于 0.8、发行版或容器禁止了用户命名空间、Hub 以 `root` 运行，或者某个已声明的可写目录在通往另一个已声明目录或 Hub 配置的路径上含有符号链接），回答是 `unavailable` 并附上原因，什么也不会运行。没有任何设置能让 Inkscape 在沙箱之外运行。

在没有这种沙箱的 Windows 上，这些都不适用：Inkscape 以用户的权限运行，受作业对象的限制，脚本防护依然适用。

## 结果与错误

- 回答在 `artifacts` 中列出这次调用在工作目录和交换目录中创建或修改的文件，其中包括工作文档，每个文件都带有 `path`、`size` 和 `type`。
- 要返回一个值，脚本把 `LMM_RESULT: ` 后接 JSON 作为它标准输出的**最后一行**打印出来。Hub 把这一行从 `stdout` 中取出，并把值作为 `result` 返回。没有这样的一行，或者它的 JSON 无效（这一行随后仍留在 `stdout` 中）时，`result` 为 `null`。如果输出超过 `max_output_bytes`，输出的末尾连同结果行一起丢失，回答带有 `"truncated": true`。
- 当脚本抛出异常（包括 `SystemExit`）时，引导程序把 `LMM_ERROR: ` 后接 `{"type", "message", "traceback"}` 作为标准错误的最后一行写出。Hub 把这一行从 `stderr` 中取出，并作为 `error` 返回，带有 Python 自己的回溯。
- 以非零退出码或信号结束、却没有那一行的进程（例如被某个限制杀死），给出 `error.type` 为 `ProcessError`，并带有包含退出码或信号的信息；没有回溯。

## 限制

| 限制 | 值 |
|---|---|
| 实际耗时 | Hub 的 `default_timeout_s`（默认 30 秒）。时间用完时，沙箱的每个进程，包括子进程，都会被 `SIGKILL` 杀死，回答是 `timeout`。后台作业改为最多运行 `background_timeout_s`（默认 3600 秒）。|
| `RLIMIT_CPU` | 相同的秒数；对于后台作业，是它的秒数乘以处理器的数量 |
| `RLIMIT_AS`（地址空间） | 2 GiB：更大的分配会以 `MemoryError` 失败，或者使进程结束 |
| `RLIMIT_NOFILE` | 256 个打开的文件 |
| `RLIMIT_CORE` | 0：不生成核心转储 |
| 同时存在的进程和线程 | 256（Inkscape 1.4 在 32 个处理器上导出时最多用了 38 个线程） |
| 输出 | 每个流 `max_output_bytes`；其余部分被读取并丢弃，所以进程绝不会因管道已满而阻塞 |

`get_state` 取得的截图在相同的地址空间、打开文件和核心转储限制之下渲染文档，并在 30 秒后停止。

进程结束后，沙箱中仍在运行的任何东西都会随之被杀死，包括离开了它所在进程组的进程（例如用 `setsid`），Hub 自己终止时也是如此。一次只运行一个脚本：此时的第二个请求会回答 `busy`。

## 状态

`get_state("inkscape")` 在以相同环境和限制启动的 Python 进程中读取 `current.svg`，并在 `state` 下返回：

| 键 | 内容 |
|---|---|
| `width`, `height` | 根元素的属性，按所写的原样（例如 `210mm`），或者 `null` |
| `element_count` | 元素的数量，包括根元素 |
| `layers` | 每个 `g` 元素，只要它的 `inkscape:groupmode` 为 `layer`，不论嵌套多深：`id`、`label`（`inkscape:label`） |

当 `current.svg` 不存在时，`state` 为 `{}`，并有一条警告说明文档尚不存在；查看状态绝不会创建它。已存在的 `current.svg` 无论自 Hub 启动以来是否运行过脚本都会被读取，所以较早一次运行 Hub 时留下的文档也会被描述。声明了实体的文档会被拒绝：`state` 为 `{}`，并有一条警告说明这一点。文档中的任何东西都不会被解析或获取，没有实体声明的 `DOCTYPE` 会被读取，但不会去获取它的 DTD。Hub 本身不解析任何 XML。

图层名称属于文档内容：它们按原样返回，从不被解释，无论它们说了什么。用 `inkex.Layer.new` 创建的图层，在脚本为它设置之前没有 `id`，列出时带有 `id: null`。

`get_state("inkscape")` 的回答还带有 `usage`，即如何编写它的脚本的说明，以及 `files`，即工作目录和交换目录中的最新文件。

## 截图

`inkscape --export-type=png --export-filename=<path chosen by the Hub> current.svg`，使用相同的环境，在同类沙箱中，在脚本的限制之下，有 30 秒完成。只有当文档所引用图片的目录在沙箱中可见时，这张图片才会被绘制。如果缺少 Inkscape 或它失败，`screenshot` 为 `null`，并有一条警告说明原因。随后 Hub 在返回路径之前会检查该文件。

## 连接与版本

当 `/usr/bin/python3` 存在、且 `inkscape --version` 在 5 秒内作答时，`get_state("hub")` 把 Inkscape 显示为已连接；版本是该回答中 `Inkscape` 之后的那个词（例如 `1.2.2`）。这个模块不保留进程：释放它什么也不会发生，操作员打开的 Inkscape 窗口也绝不会被动到。

## 示例

一个通过 `inkex` 添加带有矩形的图层、保存文档并返回图层标签的脚本。在全新的文档上按原样运行，它返回 `{"layers": ["Layer 1", "Notes"]}`。

```python
import json
import os

import inkex

document = inkex.load_svg(os.environ["LMM_DOCUMENT"])
svg = document.getroot()
layer = svg.add(inkex.Layer.new("Notes"))
layer.add(inkex.Rectangle.new(10, 10, 80, 40))
document.write(os.environ["LMM_DOCUMENT"])
labels = [node.label for node in svg.descendants().filter(inkex.Layer)]
print("LMM_RESULT: " + json.dumps({"layers": labels}))
```

## `inkex` 1.4：不报错的陷阱

在 Inkscape 1.4 中观察到。

- `inkex.Circle.new(a, b)` 和 `inkex.Ellipse.new(a, b)` 接受两个参数，而第二个参数并不是圆心：`inkex.Circle.new(64, 64)` 给出 `cx="64.0" cy="0.0" r="64.0"`，一个贴在文档上边缘的圆。给第三个参数会抛出 `TypeError`。请先创建元素，然后明确地设置 `cx` 和 `cy`。
- `inkex.Path` 没有线段方法（`M`、`L`、`C`、`Z`、`moveTo`、`lineTo`）。请改为设置 `path` 元素的 `d` 属性，例如用 `lxml.etree.SubElement` 和 `.set("d", ...)`。
- 文档会在两个脚本之间保留：一个脚本添加的内容，对下一个脚本依然存在。重建整幅图的脚本，要先删除根元素的子元素（`for child in list(svg): svg.remove(child)`）。

## 防护的局限

- 沙箱限制的是脚本能够触及什么，而不是它对所触及的东西做什么：脚本可以覆盖或删除 `extra_write_roots` 目录中的任何东西。
- 这些限制是针对每个进程的：不是所有进程合计的内存，也不是脚本在它可以写入的目录中填满的磁盘。
- 在 Windows 上，脚本以用户的权限运行；那里的防护是防备意外的安全网，不是沙箱。
