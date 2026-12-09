# Krita 模块

**状态：已在 Krita 5.2.9（Debian 13 软件包）中、于虚拟 X 显示上试用，尚未从 Scripter 试用。** 桥接程序是根据 Krita 5 公开的 Python API（`krita` 模块及其 `Krita` 类）编写的。它在 `xvfb-run` 下启动的 Krita 5.2.9 中运行，使用一个临时配置文件，其中一个单行的启动扩展在界面线程中运行生成的文件（就像 Scripter 所做的那样），由 Hub 通过 stdio 上的 MCP 驱动。`get_state("hub")` 把 `krita` 列为已连接，版本为 `5.2.9`；没有文档时，`get_state("krita")` 返回 `document: null`；一个脚本创建了 300 × 200 的文档并在窗口中打开它；随后状态列出了该文档（`RGBA`、`U8`、配置文件 `sRGB-elle-V2-srgbtrc.icc`）、它的 `Background` 图层，以及一张 300 × 200 像素的 PNG 截图（RGBA，权限 600）；下面的示例添加了一个图层，接下来的状态列出了两个图层；一个抛出异常的脚本返回了它的回溯，行号正确。启动之后，一次调用耗时 1 到 7 毫秒。那次运行没有包括：从 Scripter 本身启动桥接程序（菜单路径、传给它的环境变量、Scripter 关闭时它的生命周期）。

## 它做什么

Hub 以 `tcp` 模式连接 Krita。桥接程序在 Krita 的 Python 内部运行，只监听 `127.0.0.1`，并运行 Hub 发来的脚本：

- `execute_script` 在 Krita 内部运行一个完整的 Python 脚本，并返回它打印的内容、它的 `result` 变量的值，以及它失败时 Python 自己的回溯。
- `get_state` 返回活动文档、它的图层和活动图层，以及文档的 PNG 截图的路径。

桥接程序是生成的文件 `bridges/generated/krita_bridge.py`：公共内核（`bridges/_core.py`）加上 Krita 适配器（`bridges/adapters/krita.py`），由 `python3 scripts/build_bridges.py` 组装。它只使用 Python 标准库，在 Python 3.9 或更高版本上加载。它不持有令牌：启动时读取令牌文件。

软件包把同一个文件安装为 `/usr/share/libremodular-mcp/bridges/krita_bridge.py`。下面的命令先写克隆中的桥接文件，再写软件包中的那个。

## 启动桥接程序

桥接程序从不自行启动。Krita 的 Python 插件目录中什么也没有安装，那里可能存放着用户自己的扩展：本项目的代码和这套流程都不会在那里写入。操作员每次都从 Krita 的 Scripter 中，手动运行生成的文件。

1. 如果令牌还不存在，创建一次：

   ```sh
   libremodular-mcp init
   ```

2. 在 Hub 的配置 `~/.config/libremodular-mcp/config.toml` 中启用 Krita：

   ```toml
   [apps.krita]
   enabled = true
   mode = "tcp"
   port = 9302
   ```

3. 启动 Krita。桥接程序读取两个环境变量：

   | 变量 | 默认值 |
   |---|---|
   | `LIBREMODULAR_BRIDGE_PORT` | `9302` |
   | `LIBREMODULAR_TOKEN_PATH` | `$XDG_CONFIG_HOME/libremodular-mcp/token`，或者 `~/.config/libremodular-mcp/token`（当 `XDG_CONFIG_HOME` 未设置或为相对路径时） |

   使用 `init` 和上面配置的默认值时，不需要设置任何东西。否则，请在 Krita 启动之前设置它们，例如在终端中：

   ```sh
   LIBREMODULAR_BRIDGE_PORT=9302 \
   LIBREMODULAR_TOKEN_PATH=/home/alice/.config/libremodular-mcp/token \
   krita
   ```

   桥接程序在它的文件运行时读取这些变量，所以也可以在下一步之前，通过 `os.environ` 在 Scripter 中设置它们。

4. 打开 Scripter（在 Krita 5 中位于菜单 *Tools → Scripts → Scripter* 下，确切的菜单路径尚未确认）并运行：

   ```python
   exec(open("/home/alice/LibreModular-MCP/bridges/generated/krita_bridge.py", encoding="utf-8").read())
   ```

   使用已安装的软件包时：

   ```python
   exec(open("/usr/share/libremodular-mcp/bridges/krita_bridge.py", encoding="utf-8").read())
   ```

   桥接程序在后台线程中启动，Krita 仍然可以使用。它会在进程的错误流上写一行，当 Scripter 重定向该流时，也会写在 Scripter 的输出中：

   ```text
   LMM bridge listening on 127.0.0.1:9302
   ```

   如果令牌文件是符号链接、属于另一个用户、组或其他人可读或可写、不是普通文件，或者其中不是由 `libremodular-mcp init` 生成的令牌，桥接程序就拒绝启动。它一直运行到 Krita 退出；要提前停止，请在 Scripter 中运行 `stop()`。

要从模型一侧检查连接，请以目标 `hub` 调用 `get_state`：Krita 被列出，带有 `connected: true` 和 Krita 报告的版本。

## 更新桥接程序

Krita 运行的是启动时加载的桥接程序：更新克隆或软件包并不会改变正在运行的桥接程序。`hub` 上的 `get_state` 会显示 `bridge_version`；这里所描述的桥接程序是版本 `2`。Hub 仍然可以驱动版本 `1` 的桥接程序，但当那个桥接程序为一个客户端服务时，另一个客户端得到的是 `unavailable` 而不是 `busy`，而且它的脚本收不到 `LMM_SHARED_DIR`。更新之后：

1. 退出 Krita，这会结束正在运行的桥接程序。
2. 如果您把 `krita_bridge.py` 复制到了别处，请用新文件替换那份副本。克隆把它放在 `bridges/generated/` 中，软件包把它安装在 `/usr/share/libremodular-mcp/bridges/` 中。
3. 按“启动桥接程序”中的做法，重新启动 Krita 和桥接程序。
4. 对 `hub` 调用 `get_state`，检查 `bridge_version` 是 `2`。

## 脚本能看到什么

每个脚本都在一个全新的命名空间中运行，其中包含：

| 名称 | 它是什么 |
|---|---|
| `Krita` | Krita 的 Python API 的类；`Krita.instance()` 就是应用本身 |
| `LMM_WORK_DIR` | Hub 为这个应用的文件准备的私有目录 |
| `LMM_SHARED_DIR` | 同一个客户端的各个应用共用的目录，用来把文件从一个应用传给另一个应用 |

- 脚本以名称 `<libremodular>` 编译：回溯中的行号就是脚本的行号。
- 脚本打印的内容会在 `stdout` 和 `stderr` 中返回。把 `result` 设为 JSON 能够表示的值，就可以把它返回；任何其他值都会返回 `null`，并在 `stderr` 后附加一条警告。
- 脚本运行期间创建的文件是私有的（创建掩码 `077`）。
- Krita 的 API 必须在它的界面线程中使用。当桥接程序在 Krita 内部启动时（存在 `Krita` 实例，并且有 Qt 应用在运行），适配器会创建一个存在于该线程中的小型 Qt 对象；每个脚本通过一个排队信号交给它，连接线程等待结果。这里不使用从连接线程启动的 `QTimer`：该线程没有 Qt 事件循环，定时器永远不会触发。在 Krita 之外（没有 `krita` 模块，或者安装了 PyQt 但没有运行中的 Qt 应用），脚本被直接调用。排队信号这条路径已在 Krita 5.2.9 中运行过（见上面的状态）。
- 一个永不返回的脚本会阻塞 Krita 的界面；Hub 回答 `timeout`，然后在脚本结束之前回答 `busy`，并且在此期间绝不发送第二个脚本。

## 状态

`get_state("krita")` 在 `state` 下返回：

| 键 | 内容 |
|---|---|
| `document` | 没有活动文档时为 `null`；否则是下面这些键 |
| `document.name` | 文档的名称 |
| `document.width`, `document.height` | 它的尺寸，单位为像素 |
| `document.color_model`, `document.color_depth`, `document.color_profile` | 按 Krita 的叫法，例如 `RGBA`、`U8`、`sRGB-elle-V2-srgbtrc.icc` |
| `document.layers` | 顶层图层：`id`（Krita 的唯一标识）、`name`、`visible`、`opacity`（0 到 255，按 Krita 报告的值）、`type`（例如 `paintlayer`、`grouplayer`、`vectorlayer`） |
| `document.active_layer` | 活动图层的 `id`，或者 `null` |

图层组只被列为一个图层；它们的子图层不会列出。

文档和图层的名称属于文档内容：它们按原样返回，从不被解释，无论它们说了什么。

当无法使用 Krita 的 API 时（文件是在 Krita 之外运行的），`state` 为 `{}`，`app_version` 为 `unknown`，`warnings` 会说明这一点。

## 截图

截图是活动文档的投影：Krita 显示的合并图像，在 `Document.waitForDone` 之后用 `Document.projection` 读取，并以 PNG 保存到 Hub 选定的路径。投影是一份副本；文档本身不会被保存、导出或改变。没有活动文档时没有截图（`screenshot: null`）。随后 Hub 在返回路径之前会检查该文件。

## 示例

一个向活动文档添加空白绘画图层的脚本。在只有 `Background` 图层的新文档上按原样运行，它返回 `{"layers": ["Background", "Notes"]}`。

```python
document = Krita.instance().activeDocument()
layer = document.createNode("Notes", "paintlayer")
document.rootNode().addChildNode(layer, None)
document.refreshProjection()
result = {"layers": [node.name() for node in document.topLevelNodes()]}
```

## 局限

- Hub 的脚本防护看不到 Krita 自己的保存和导出功能：脚本可以通过 `Document.saveAs` 或 `Document.exportImage` 覆盖文件。防护是防备意外的安全网，不是沙箱。
- 脚本以用户的权限，在 Krita 的 Python 内部运行。
- 桥接程序一次只服务一个连接。Hub 为每个请求打开一个连接，并随着回答关闭它，所以多个客户端可以轮流使用同一个 Krita。脚本运行期间，另一个客户端得到 `busy`。Krita 的文档对每个客户端都是相同的。
- `Document.exportImage` 和 `Document.saveAs` 会打开文件格式的选项对话框并等待回答，这会阻塞 Krita 的界面。在脚本运行期间，桥接程序会为这两个调用打开文档的批处理模式，并在之后恢复原状，所以它们返回 `True` 或 `False`（`False`：Krita 无法写入文件，例如因为文件夹不存在），也不会打开任何对话框。脚本不需要 `document.setBatchmode(True)`。在脚本之外，在 Scripter 或 Krita 自己的菜单中，什么也不会改变。
- Krita 的 Python API 中没有绘制笔触的调用。脚本自己绘制笔触（在 `QImage` 上使用 Qt 的 `QPainter`），用 `node.setPixelData` 把像素写入图层（字节顺序为蓝、绿、红、alpha），然后可以运行 Krita 自己的滤镜，例如 `Krita.instance().filter("oilpaint")`。
