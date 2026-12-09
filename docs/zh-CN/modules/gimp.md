# GIMP 模块

**状态：已在不带界面启动的 GIMP 3.0.4 中试用，尚未在交互式 Python 控制台中试用。** 桥接程序是根据 GIMP 3.0 公开的 API（GObject Introspection：`gi.repository.Gimp`、`Gio`、`GLib`）编写的。它在 GIMP 3.0.4（Debian 13 软件包）中运行，该 GIMP 用 `gimp-3.0 --new-instance --no-interface --batch-interpreter
python-fu-eval -b` 启动，批处理命令先运行桥接文件，然后调用 `serve_main_thread()`（见“启动桥接程序”）。在这次由 Hub 通过 MCP 驱动的运行中，`get_state("hub")` 把 `gimp` 列为已连接，版本为 `3.0.4`；一个脚本创建了图像和图层，用 `layer.fill(Gimp.FillType.FOREGROUND)` 填充图层，并把图像导出到 `LMM_WORK_DIR`（`status: ok`，一个 128 × 128 像素的 PNG），随后第二个脚本做了同样的事，桥接程序仍然保持连接；`get_state("gimp")` 返回了下面的键，以及一张 200 × 100 像素、权限为 600 的 PNG 截图；一个失败的脚本返回了它的回溯，行号正确。同样的命令带着界面在虚拟屏幕（`xvfb-run`）上运行，结果相同。下面标注为未确认的说法，不属于这些运行。

## 它做什么

Hub 以 `tcp` 模式连接 GIMP。桥接程序在 GIMP 的 Python 内部运行，只监听 `127.0.0.1`，并运行 Hub 发来的脚本：

- `execute_script` 在 GIMP 内部运行一个完整的 Python 脚本，并返回它打印的内容、它的 `result` 变量的值，以及它失败时 Python 自己的回溯。
- `get_state` 返回已打开的图像、活动图像的图层、选区，以及活动图像的 PNG 截图的路径。

桥接程序是生成的文件 `bridges/generated/gimp_bridge.py`：公共内核（`bridges/_core.py`）加上 GIMP 适配器（`bridges/adapters/gimp.py`），由 `python3 scripts/build_bridges.py` 组装。它只使用 Python 标准库，在 Python 3.9 或更高版本上加载。它不持有令牌：启动时读取令牌文件。

软件包把同一个文件安装为 `/usr/share/libremodular-mcp/bridges/gimp_bridge.py`。下面的命令先写克隆中的桥接文件，再写软件包中的那个。

## 启动桥接程序

桥接程序从不自行启动。它不会被放进插件目录或自动加载目录：操作员每次都手动启动它，在 GIMP 的 Python 控制台中，或者通过不带界面启动的 GIMP 的批处理命令（见“不带界面启动”）。

1. 如果令牌还不存在，创建一次：

   ```sh
   libremodular-mcp init
   ```

2. 在 Hub 的配置 `~/.config/libremodular-mcp/config.toml` 中启用 GIMP：

   ```toml
   [apps.gimp]
   enabled = true
   mode = "tcp"
   port = 9301
   ```

3. 启动 GIMP。桥接程序读取两个环境变量，GIMP 会把它们传给它的插件，包括 Python 控制台（上面的运行没有这样做，它是在批处理实例的进程环境中设置它们的）：

   | 变量 | 默认值 |
   |---|---|
   | `LIBREMODULAR_BRIDGE_PORT` | `9301` |
   | `LIBREMODULAR_TOKEN_PATH` | `$XDG_CONFIG_HOME/libremodular-mcp/token`，或者 `~/.config/libremodular-mcp/token`（当 `XDG_CONFIG_HOME` 未设置或为相对路径时） |

   使用 `init` 和上面配置的默认值时，不需要设置任何东西。否则，请在 GIMP 启动之前设置它们，例如在终端中：

   ```sh
   LIBREMODULAR_BRIDGE_PORT=9301 \
   LIBREMODULAR_TOKEN_PATH=/home/alice/.config/libremodular-mcp/token \
   gimp-3.0
   ```

   桥接程序是在它的文件运行时读取这些变量，而不是在 GIMP 启动时，所以也可以在下一步之前，在控制台本身中设置它们：

   ```python
   import os
   os.environ["LIBREMODULAR_BRIDGE_PORT"] = "9301"
   os.environ["LIBREMODULAR_TOKEN_PATH"] = "/home/alice/.config/libremodular-mcp/token"
   ```

4. 打开 Python 控制台（在 GIMP 3.0 中位于菜单 *Filters → Development → Python-Fu* 下，确切的菜单路径尚未确认），然后运行生成的文件：

   ```python
   exec(open("/home/alice/LibreModular-MCP/bridges/generated/gimp_bridge.py", encoding="utf-8").read())
   ```

   使用已安装的软件包时：

   ```python
   exec(open("/usr/share/libremodular-mcp/bridges/gimp_bridge.py", encoding="utf-8").read())
   ```

   桥接程序在后台线程中启动，控制台仍然可以使用。它会在进程的错误流上写一行（当 GIMP 是从终端启动时可见），当控制台重定向该流时，也会写在控制台中（未确认）：

   ```text
   LMM bridge listening on 127.0.0.1:9301
   ```

   端口就是实际绑定的那个。如果令牌文件是符号链接、属于另一个用户、组或其他人可读或可写、不是普通文件，或者其中不是由 `libremodular-mcp init` 生成的令牌，桥接程序就拒绝启动，并在控制台中给出一条信息。

5. 请保持控制台打开。在 GIMP 3 中，Python 控制台是一个在自己进程中运行的插件；桥接程序就存在于那个进程中，并在控制台关闭时停止（未确认）。要在不关闭控制台的情况下停止桥接程序，请在其中运行 `stop()`。

### 不带界面启动

使用 `--no-interface` 时，GIMP 没有事件循环，批处理命令就是运行桥接程序的那个进程的全部生命：命令结束时，那个进程以及其中的桥接程序也随之结束（GIMP 本身仍然运行）。请在批处理命令中运行桥接文件，并通过调用桥接文件定义的 `serve_main_thread()`，把主线程交给桥接程序：

```sh
LIBREMODULAR_BRIDGE_PORT=9301 \
LIBREMODULAR_TOKEN_PATH=/home/alice/.config/libremodular-mcp/token \
gimp-3.0 --new-instance --no-interface --batch-interpreter python-fu-eval \
  -b "exec(open('/home/alice/LibreModular-MCP/bridges/generated/gimp_bridge.py', encoding='utf-8').read()); serve_main_thread()"
```

使用已安装的软件包时：

```sh
LIBREMODULAR_BRIDGE_PORT=9301 \
LIBREMODULAR_TOKEN_PATH=/home/alice/.config/libremodular-mcp/token \
gimp-3.0 --new-instance --no-interface --batch-interpreter python-fu-eval \
  -b "exec(open('/usr/share/libremodular-mcp/bridges/gimp_bridge.py', encoding='utf-8').read()); serve_main_thread()"
```

`--batch-interpreter python-fu-eval` 是必需的：`python-eval` 不是 GIMP 3.0.4 的解释器，而 `--batch-interpreter-args` 并不存在。`serve_main_thread()` 在调用它的线程中转动 GLib 的主循环，使桥接程序排队的脚本在那里运行。它在桥接程序停止时返回（`stop()`），如果您传入 `serve_main_thread(seconds=600)`，则在 `seconds` 之后返回，或者在按 Ctrl+C 时返回；随后批处理命令结束，桥接程序也随之结束。没有调用它的批处理命令，或者结束了自己循环的批处理命令，一返回就会关闭端口 9301。上面的运行还传入了 `--no-data --no-fonts`，并使用了自己的配置文件目录，以免动到操作员的配置文件。

即使不带界面，GIMP 3.0.4 仍然需要一个它能够连接的 X 显示：没有显示时，同样的命令会以 `Gtk-WARNING: cannot open display` 和退出码 1 停止，端口 9301 从未打开。在没有屏幕的机器上，请给它一个虚拟 X 服务器。

要从模型一侧检查连接，请以目标 `hub` 调用 `get_state`：GIMP 被列出，带有 `connected: true` 和 GIMP 报告的版本。

## 更新桥接程序

GIMP 运行的是启动时加载的桥接程序：更新克隆或软件包并不会改变正在运行的桥接程序。`hub` 上的 `get_state` 会显示 `bridge_version`；这里所描述的桥接程序是版本 `2`。Hub 仍然可以驱动版本 `1` 的桥接程序，但当那个桥接程序为一个客户端服务时，另一个客户端得到的是 `unavailable` 而不是 `busy`，而且它的脚本收不到 `LMM_SHARED_DIR`。更新之后：

1. 退出 GIMP，这会结束正在运行的桥接程序。
2. 如果您把 `gimp_bridge.py` 复制到了别处，请用新文件替换那份副本。克隆把它放在 `bridges/generated/` 中，软件包把它安装在 `/usr/share/libremodular-mcp/bridges/` 中。
3. 按“启动桥接程序”中的做法，重新启动 GIMP 和桥接程序。
4. 对 `hub` 调用 `get_state`，检查 `bridge_version` 是 `2`。

## 脚本能看到什么

每个脚本都在一个全新的命名空间中运行，其中包含：

| 名称 | 它是什么 |
|---|---|
| `Gimp`, `Gio`, `GLib` | 内省模块，在能够导入时提供 |
| `images()` | GIMP 中已打开的图像，与 `Gimp.get_images()` 列出的相同 |
| `LMM_WORK_DIR` | Hub 为这个应用的文件准备的私有目录 |
| `LMM_SHARED_DIR` | 同一个客户端的各个应用共用的目录，用来把文件从一个应用传给另一个应用 |

- 脚本以名称 `<libremodular>` 编译：回溯中的行号就是脚本的行号。
- 脚本打印的内容会在 `stdout` 和 `stderr` 中返回。把 `result` 设为 JSON 能够表示的值，就可以把它返回；任何其他值都会返回 `null`，并在 `stderr` 后附加一条警告。
- 脚本运行期间创建的文件是私有的（创建掩码 `077`）。
- 桥接程序通过 `GLib.idle_add` 把每个脚本交给 GIMP 的主线程，并等待它：GIMP 的 API 不应从另一个线程调用。这在不带界面、主线程位于 `serve_main_thread()` 之内的 GIMP 3.0.4 中可行；在交互式控制台中尚未试过。在 GIMP 之外，即使在安装了 `gi` 和 GIMP 类型库的机器上，调用也直接在桥接程序自己的线程中进行，因为没有任何主循环会去运行它。
- 一个永不返回的脚本会阻塞 GIMP 的主线程；Hub 回答 `timeout`，然后在脚本结束之前回答 `busy`，并且在此期间绝不发送第二个脚本。
- 脚本中的 `sys.exit()` 以 `SystemExit` 错误结束脚本，而不是结束桥接程序。

## 状态

`get_state("gimp")` 在 `state` 下返回：

| 键 | 内容 |
|---|---|
| `images` | 每个已打开的图像：`id`、`name`、`width`、`height`、`color_mode`（GIMP 给基本类型起的短名称：观察到了 `rgb`；预期有 `gray` 和 `indexed`，未确认） |
| `active_image` | 没有打开图像时为 `null`；否则是 `Gimp.get_images()` 返回的第一个图像，带有下面这些键 |
| `active_image.id`, `active_image.name` | 与 `images` 中相同 |
| `active_image.layers` | 顶层图层：`id`、`name`、`visible`、`opacity`（0 到 100）、`blend_mode`（例如 `normal`、`multiply`） |
| `active_image.active_layer` | 第一个被选中图层的 `id`，或者 `null` |
| `active_image.selection` | 没有选区时为 `null`，否则是它的边界框：`x`、`y`、`width`、`height` |

GIMP 把哪个图像列在第一位，也就是把哪个称为活动图像，只在打开一个图像时得到确认；打开多个时，则未确认。没有演练非空选区：只观察到了 `selection: null`。图层组只被列为一个图层；它们的子图层不会列出。

图像和图层的名称属于文档内容：它们按原样返回，从不被解释，无论它们说了什么。

当无法使用 GIMP 的 API 时（文件是在 GIMP 之外运行的，无论是否安装了 `gi`），`state` 为 `{}`，`app_version` 为 `unknown`，`warnings` 会说明这一点。

## 截图

截图是活动图像的 PNG。桥接程序复制图像，合并副本中的可见图层，用 `Gimp.file_save` 把副本导出到 Hub 选定的路径，然后删除副本。导出用户自己的图像会改变 GIMP 为之后的导出所记住的文件名；副本则不会动它。没有打开的图像时没有截图（`screenshot: null`）。随后 Hub 在返回路径之前会检查该文件。

## 示例

一个向活动图像添加透明图层的脚本。它没有按原样运行过（它需要一个已打开的图像，而且 `Gimp.displays_flush()` 没有演练过）；一个创建了自己的图像和图层的类似脚本在 GIMP 3.0.4 中运行过，并返回了 `{'layers': ['<name of the layer>']}`。

```python
image = images()[0]
layer = Gimp.Layer.new(
    image,
    "Notes",
    image.get_width(),
    image.get_height(),
    Gimp.ImageType.RGBA_IMAGE,
    100.0,
    Gimp.LayerMode.NORMAL,
)
image.insert_layer(layer, None, 0)
Gimp.displays_flush()
result = {"layer": layer.get_id(), "layers": [item.get_name() for item in image.get_layers()]}
```

## GIMP 3.0 API：改名的调用与无声的失败

在 GIMP 3.0.4 中观察到。凭 GIMP 2.10 的记忆写出的脚本，会以 `AttributeError` 或 `TypeError` 失败；请在运行的 GIMP 中读取 `dir()`，而不要就此断定 API 坏了。

| 要做的事 | GIMP 2.10 | GIMP 3.0 |
|---|---|---|
| 创建图像 | `Gimp.Image.new(w, h, Gimp.ImageType.RGBA_IMAGE)` | `Gimp.Image.new(w, h, Gimp.ImageBaseType.RGB)`：第三个参数是基本类型 |
| 生成颜色 | `Gimp.RGBA(r, g, b, a)` | `Gimp.color_parse_hex("#14181c")`，它返回一个 `Gegl.Color`；`Gimp.RGBA` 和 `Gimp.RGB` 并不存在 |
| 选择矩形 | `Gimp.image_select_rectangle(image, Gimp.ChannelOp.REPLACE, ...)` | `image.select_rectangle(Gimp.ChannelOps.REPLACE, ...)`：一个实例方法，并且 `ChannelOp` 变成了 `ChannelOps` |
| 用前景色填充 | `Gimp.edit_bucket_fill(image, layer, Gimp.BucketFillType.FG, ...)` | `layer.fill(Gimp.FillType.FOREGROUND)`；`BucketFillType` 变成了 `FillType` |
| 加载文件 | `Gimp.File.load(gfile)` | `Gimp.file_load(Gimp.RunMode.NONINTERACTIVE, gfile)` |
| 设置活动图层 | `Gimp.image_set_active_layer(image, layer)` | 不存在 |

有四个调用失败时不会抛出错误：

- 对属于另一个图像的图层调用 `image.insert_layer(layer, None, 0)`，什么也不会发生：`image.get_layers()` 仍然是空的。请先用 `Gimp.Layer.new_from_drawable(layer, image)` 复制它，再插入副本。
- `layer.edit_bucket_fill(...)` 让一个 `Gimp.ImageBaseType.RGB` 图像的图层保持完全透明（拼合后的图像读数为 `srgba(0,0,0,0)`），而 `layer.fill(Gimp.FillType.FOREGROUND)` 则填充了它。桥接程序不保证有活动图层，而油漆桶填充似乎需要它。
- `layer.fill(Gimp.FillType.FOREGROUND)` 忽略选区，填充整个图层。选中一个椭圆时，用这种方式填充的透明图层，在它的角落读到 alpha 为 1.0；而 `layer.edit_fill(Gimp.FillType.FOREGROUND)` 遵守选区（角落 alpha 为 0.0，中心为 1.0）。要填充选区，请使用 `edit_fill`。
- 高度为负（`-1`，“保持比例”）的 `layer.scale(width, height, local_origin)` 什么也不做；给两个正的尺寸时，它会调整图层的大小。

## 局限

- Hub 的脚本防护看不到 GIMP 自己的保存和导出功能：脚本可以通过 `Gimp.file_save` 覆盖文件。防护是防备意外的安全网，不是沙箱。
- 脚本以用户的权限，在 GIMP 的 Python 内部运行。
- 桥接程序一次只服务一个连接。Hub 为每个请求打开一个连接，并随着回答关闭它，所以多个客户端可以轮流使用同一个 GIMP。脚本运行期间，另一个客户端得到 `busy`。GIMP 的文档对每个客户端都是相同的。
