# LibreOffice 模块

**状态：已在 LibreOffice 24.2.7.2 和 25.2.3.2 中试用。** 适配器和启动器是根据 UNO 公开的 API，以及在 LibreOffice 25.2.3.2 上所做的测量编写的；随后它们对 LibreOffice 24.2.7.2（Ubuntu 24.04 的软件包 `libreoffice-core`、`-writer`、`-calc`、`-impress` 和 `python3-uno`，使用系统的 `/usr/bin/python3` 3.11.15）和 LibreOffice 25.2.3.2（Debian 13 的软件包，使用系统的 `/usr/bin/python3` 3.13.5）运行，方式有两种：

- 不带界面，通过 `cargo test --test libreoffice_real -- --ignored --nocapture`，它在临时的配置文件和端口上启动自己的 LibreOffice，用启动器提供的环境启动生成的桥接程序，并通过 Hub 驱动这三个目标（两个版本都通过）；
- 在虚拟 X 显示上带窗口，由真正的 `libremodular-launch` 启动，由真正的 `libremodular-mcp` 通过 stdio 上的 MCP 驱动：`get_state("hub")` 把三个目标列为已连接，模式为 `uno`，版本为 LibreOffice 的版本（先是 `24.2.7.2`，然后是 `25.2.3.2`）；在窗口中打开一个 Calc 文档之后，一个脚本写入了两个单元格，`get_state` 描述了这张表并返回了一张 PNG 截图，一个针对 Writer 的脚本被 `WrongDocumentType` 拒绝，`--stop` 结束了桥接程序，并让 LibreOffice 继续运行。

没有打开任何文档时脚本会怎样（它会运行，`doc` 被设为 `None`，并且可以创建第一个文档），是在这两次运行之后加入的。它只对 LibreOffice 24.2.7.2 运行过，不带界面时（`cargo test --test libreoffice_real`）和在虚拟 X 显示上带窗口时（本页末尾的示例）都是如此。在 LibreOffice 开始监听之前就启动的桥接程序，以及它随后报告的版本，不带界面时对 25.2.3.2 运行过：见*局限*。

那些运行没有包括：真实的桌面会话、包含多个工作表或多页的文档（它的截图显示什么）、与这三个类别并存的其他类型的已打开文档，以及启动比桥接程序等待时间更长的 LibreOffice（见*局限*中的版本）。适配器的单元测试使用一个假的 `uno`，无论是否安装了 LibreOffice，运行结果都相同。

## 它做什么

Hub 以 `uno` 模式连接 LibreOffice，通过**共用一个桥接程序的三个目标**：

| 目标 | 类别 | 它服务的文档 |
|---|---|---|
| `libreoffice-writer` | `writer` | 文本文档 |
| `libreoffice-calc` | `calc` | 电子表格 |
| `libreoffice-impress` | `impress` | 演示文稿 |

桥接程序是一个独立的 Python 进程，不是插件：对于每个请求，它都连接 LibreOffice 所监听的 UNO 端口，并在那里运行脚本。Hub 从不使用 UNO：它在 `bridge_port` 上与桥接程序交谈，就像与其他任何桥接程序一样，并在每个请求中指明目标的类别。由于桥接程序一次只运行一个脚本，在一个目标上运行脚本时，对另一个目标的请求会回答 `busy`。

- `execute_script` 针对目标所属类别的**当前文档**运行一个完整的 Python 脚本，当 LibreOffice 没有当前文档时则把 `doc` 设为 `None`，并返回它打印的内容、它的 `result` 变量的值，以及它失败时错误的回溯。
- `get_state` 列出已打开的文档，描述活动的那个，并返回它的 PNG 截图的路径。

桥接程序是生成的文件 `bridges/generated/uno_bridge.py`：公共内核（`bridges/_core.py`）加上适配器（`bridges/adapters/uno.py`），由 `python3 scripts/build_bridges.py` 组装。除了请求需要时才导入的 `uno` 之外，它只使用 Python 标准库；它在 Python 3.9 或更高版本上加载，有没有 `uno` 都可以。它不持有令牌。

软件包把同一个文件安装为 `/usr/share/libremodular-mcp/bridges/uno_bridge.py`。下面的命令先写克隆中的桥接文件，再写软件包中的那个。

## 首先要知道的局限

**LibreOffice 的 UNO 端口没有身份验证。** 任何能连接到它的人都可以驱动 LibreOffice：打开、修改、保存和关闭文档，并以用户的权限触及 LibreOffice 的 Python 所能触及的一切。它不需要令牌，不经过任何脚本防护，也不会在审计日志中留下任何东西。只有桥接程序受令牌保护，而且只是针对 Hub 一侧。

- LibreOffice 被告知只监听 `127.0.0.1`，所以机器之外的任何东西都无法触及它。这台机器上能够向该端口打开连接的其他任何进程都可以。
- LibreOffice 是否按用户过滤连接，尚未确认：上面的运行都是以同一个用户连接的。请假定它不会。
- 只要 LibreOffice 是带着 `--accept` 启动的，这个端口就一直存在。不需要时请关闭那个实例；启动器绝不会替您这样做。
- Hub 的脚本防护只查看通过 `execute_script` 发送的脚本。直接与 UNO 端口交谈的程序，它是看不到的。

## 启动

LibreOffice 和桥接程序从不由 Hub 启动，也从不应模型的一句话而启动。两者都在操作员明确的操作下启动。

请在 `~/.config/libremodular-mcp/config.toml` 中启用这些目标。这三个目标是同一个 LibreOffice 和同一个桥接程序：已启用的目标必须使用相同的端口，否则启动器会拒绝。下面的值是默认值。

```toml
[apps.libreoffice-writer]
enabled = true
mode = "uno"
uno_port = 2002
bridge_port = 9304

[apps.libreoffice-calc]
enabled = true

[apps.libreoffice-impress]
enabled = true
```

`uno_port` 是 LibreOffice 监听的端口，只有启动器使用它；`bridge_port` 是桥接程序的端口，也就是 Hub 连接的那一个。

### 用启动器

如果令牌还不存在，先创建一次（`libremodular-mcp init`），然后：

```sh
libremodular-launch libreoffice --bridge-file /home/alice/LibreModular-MCP/bridges/generated/uno_bridge.py
```

使用已安装的软件包时：

```sh
libremodular-launch libreoffice --bridge-file /usr/share/libremodular-mcp/bridges/uno_bridge.py
```

它先启动带窗口的 LibreOffice，再启动桥接程序，然后返回。一次运行的输出：

```text
LibreOffice started (process 32212), listening for UNO on 127.0.0.1:2002
bridge started (process 32213), listening on 127.0.0.1:9304
a script runs on the current document of its target's family, or with doc set to None when none is open
stop the bridge with 'libremodular-launch libreoffice --stop'; LibreOffice is yours to close
```

启动器做什么，不做什么：

- LibreOffice 以 `/usr/bin/soffice --accept=socket,host=127.0.0.1,port=2002;urp;
  --norestore --nologo --nodefault` 的方式启动，使用固定的参数列表，不经过 shell，也不带 `--headless`。它得到启动器的环境，名称以 `LIBREMODULAR_` 开头的变量除外。
- 桥接程序以 `/usr/bin/python3 <the bridge file>` 的方式启动，环境变量恰好是下面这些：启动器所拥有的 `PATH`、`HOME`、`LANG` 和 `LC_ALL`，让系统的 Python 能找到 `uno` 的 `LD_LIBRARY_PATH`（`/usr/lib/libreoffice/program`）和 `PYTHONPATH`（`/usr/lib/python3/dist-packages`），以及 `LIBREMODULAR_UNO_PORT`、`LIBREMODULAR_BRIDGE_PORT` 和 `LIBREMODULAR_TOKEN_PATH`。令牌本身不在任何参数和变量中：桥接程序读取那个文件。
- 两个进程都是分离的，各自在自己的进程组中，输入和输出都不送往任何地方。启动器返回后它们继续运行。
- 桥接文件必须是指向普通文件的绝对路径，不能是链接，属主是您或 root，且组和其他人不可写。用 `002` 的 `umask`（许多 Debian 账户的默认值）新做出的克隆，权限为 `664`，启动器会拒绝：请运行一次 `chmod 600 /home/alice/LibreModular-MCP/bridges/generated/uno_bridge.py`。软件包安装的文件属于 root，权限为 `644`：无需改动。存放该文件的目录不会被检查。
- **如果您的 LibreOffice 已在运行，它就拒绝启动**（您的用户的一个 `soffice.bin` 进程，从 `/proc` 读取）。它从不附着到可能存有未保存工作的实例上，也从不关闭不是它启动的实例。请关闭 LibreOffice 后再运行，或者按下面所示自己启动 LibreOffice。
- 当较早一次启动的桥接程序仍在运行时，它拒绝启动第二个桥接程序。
- 它启动的进程记录在 `$XDG_RUNTIME_DIR/libremodular-mcp/launch/libreoffice.pids` 中（目录 `700`，文件 `600`）：

  ```text
  soffice 32212
  bridge 32213 /home/alice/LibreModular-MCP/bridges/generated/uno_bridge.py
  ```

  第一个数字是启动器启动的进程；它不是系统列出的 `soffice.bin` 进程（那次运行中是 32240）。

`libremodular-launch libreoffice --stop` 结束桥接程序，**只在检查了记录下来的进程仍然是那个桥接程序之后**（它的某个参数恰好是桥接文件）：此后被其他程序占用的编号绝不会收到信号。它不会关闭 LibreOffice。关闭一个可能存有工作的实例是您自己的操作，信息中也这样说明。

退出码：`0` 完成；`2` 用法有误，或者是您可以排除的拒绝（没有已启用的目标、端口不一致或相同、桥接文件不可信、LibreOffice 或桥接程序已在运行）；`1` 失败（配置无法读取、没有 `XDG_RUNTIME_DIR`、有程序没有启动）。其他应用需要手动启动，并以代码 `2` 回答 `start the bridge by hand, see docs/modules/<name>.md`。

如果在 LibreOffice 启动之后桥接程序无法启动，启动器会说明这一点，只记录 LibreOffice，并让它继续运行。

### 手动

用 `--accept` 选项启动 LibreOffice。主机是数字 `127.0.0.1`，绝不是名称，因为名称可能解析为 LibreOffice 没有监听的地址：

```sh
soffice --accept="socket,host=127.0.0.1,port=2002;urp;" --norestore --nologo --nodefault
```

然后，在 LibreOffice 启动之后，用带有 `uno` 的系统 Python 启动桥接程序：

```sh
LD_LIBRARY_PATH=/usr/lib/libreoffice/program \
PYTHONPATH=/usr/lib/python3/dist-packages \
LIBREMODULAR_UNO_PORT=2002 \
LIBREMODULAR_BRIDGE_PORT=9304 \
LIBREMODULAR_TOKEN_PATH=/home/alice/.config/libremodular-mcp/token \
/usr/bin/python3 /home/alice/LibreModular-MCP/bridges/generated/uno_bridge.py
```

使用已安装的软件包时：

```sh
LD_LIBRARY_PATH=/usr/lib/libreoffice/program \
PYTHONPATH=/usr/lib/python3/dist-packages \
LIBREMODULAR_UNO_PORT=2002 \
LIBREMODULAR_BRIDGE_PORT=9304 \
LIBREMODULAR_TOKEN_PATH=/home/alice/.config/libremodular-mcp/token \
/usr/bin/python3 /usr/share/libremodular-mcp/bridges/uno_bridge.py
```

桥接程序在它的错误流上写一行，`LMM bridge listening on 127.0.0.1:9304`，并一直运行到进程被停止。如果令牌文件是链接、属于另一个用户、对组或其他人开放，或者不是由 `libremodular-mcp init` 生成的令牌，它就拒绝启动。

### 第一个文档

**即使没有打开任何文档，脚本也会运行。** 此时 `doc` 为 `None`，而 `uno`、`ctx` 和 `desktop` 照常提供，所以脚本可以自己创建文档：

LibreOffice 的启动界面不是文档：当窗口只显示该界面时运行的脚本，同样得到值为 `None` 的 `doc`（已在虚拟 X 显示上带窗口试过，LibreOffice 26.8.3.1）。

```python
if doc is None:
    doc = desktop.loadComponentFromURL('private:factory/scalc', '_blank', 0, ())
```

它创建的文档成为 LibreOffice 的当前文档：下一个请求会把它找到，作为自己的 `doc`。工厂名称是 `private:factory/swriter`、`private:factory/scalc` 和 `private:factory/simpress`。一个目标的脚本可以创建任何类别的文档；当目标的类别不是当前文档的类别时，下一个请求会被 `WrongDocumentType` 拒绝（见*错误*）。

要从模型一侧检查连接，请以目标 `hub` 调用 `get_state`：三个目标被列出，带有 `connected: true` 和 LibreOffice 报告的版本。

## 更新桥接程序

桥接程序是一个保持着启动时代码的进程：更新克隆或软件包并不会改变它。`hub` 上的 `get_state` 会显示 `bridge_version`；这里所描述的桥接程序是版本 `2`。Hub 仍然可以驱动版本 `1` 的桥接程序，但当那个桥接程序为一个客户端服务时，另一个客户端得到的是 `unavailable` 而不是 `busy`，而且它的脚本收不到 `LMM_SHARED_DIR`。更新之后：

1. 结束正在运行的桥接程序：如果是启动器启动的，用 `libremodular-launch libreoffice --stop`，否则停止它的进程。
2. 如果您把 `uno_bridge.py` 复制到了别处，请用新文件替换那份副本。克隆把它放在 `bridges/generated/` 中，软件包把它安装在 `/usr/share/libremodular-mcp/bridges/` 中。
3. 按“启动”中的做法重新启动它。当您的 LibreOffice 正在运行时，启动器会拒绝：请先保存您的工作并关闭它，或者手动启动桥接程序。
4. 对 `hub` 调用 `get_state`，检查 `bridge_version` 是 `2`。

## 脚本能看到什么

脚本在桥接程序中运行，桥接程序是一个单独的进程，脚本在一个全新的命名空间中运行，其中包含：

| 名称 | 它是什么 |
|---|---|
| `uno` | `uno` 模块 |
| `ctx` | LibreOffice 的远程组件上下文 |
| `desktop` | `com.sun.star.frame.Desktop`，即应用本身 |
| `doc` | 当前文档，属于目标的类别；当 LibreOffice 没有当前文档时为 `None` |
| `LMM_WORK_DIR` | Hub 为这个应用的文件准备的私有目录 |
| `LMM_SHARED_DIR` | 同一个客户端的各个应用共用的目录，用来把文件从一个应用传给另一个应用 |

- 脚本以名称 `<libremodular>` 编译：回溯中的行号就是脚本的行号。
- 脚本打印的内容会在 `stdout` 和 `stderr` 中返回。把 `result` 设为 JSON 能够表示的值，就可以把它返回；任何其他值都会返回 `null`，并在 `stderr` 后附加一条警告。UNO 对象不是 JSON：请返回普通的值。
- 与 LibreOffice 的连接是为每个请求建立的，在 LibreOffice 尚未启动完成时，最多重试五秒。
- 当存在当前文档时，类别会在脚本的任何内容运行之前被检查。文档从不被转换：Calc 文档不会交给 Writer 脚本。
- UNO 抛出的异常以它完整的 UNO 名称报告，例如 `com.sun.star.container.NoSuchElementException`。
- 脚本通过 UNO 所做的一切（保存、关闭、导出），都以您的权限完成；Hub 的脚本防护看不到应用的保存和导出功能。

## 状态

`get_state("libreoffice-calc")`，以及另外两个目标的同样调用，在 `state` 下返回：

| 键 | 内容 |
|---|---|
| `documents` | 这三个类别的每个已打开的文档，按 LibreOffice 列出的顺序：`title` 和 `family`（`writer`、`calc` 或 `impress`）。绘图和其他组件不会列出 |
| `active` | `null`，或者活动文档的描述，见下文 |

当 LibreOffice 没有当前文档，或者它的当前文档不属于目标的类别时，`active` 为 `null`，并带有一条警告。这不是错误。桥接程序无法区分这两种情况，所以警告同时指出了两者。

| 类别 | `active` 的内容 |
|---|---|
| `writer` | `paragraphs`：段落的数量（表格列在段落旁边，不计入）；`pages`：页数，对于没有控制器的文档则为 `null` |
| `calc` | `sheets`：由 `name`、`last_column` 和 `last_row` 组成的列表，后两者是最后一个已用单元格的从零开始的索引，按 UNO 给出的值。空工作表报告 `0` 和 `0`，与只有 `A1` 内容的工作表相同 |
| `impress` | `slides`：幻灯片的数量 |

标题和工作表名称属于文档内容：它们按原样返回，从不被解释，无论它们说了什么。

当运行桥接程序的解释器无法导入 `uno` 时，`state` 为 `{}`，`app_version` 为 `unknown`，`warnings` 会说明这一点。当 LibreOffice 不接受连接时也一样，原因写在警告中。

## 截图

截图是该类别的活动文档的导出，由 LibreOffice 用它的 PNG 过滤器（`writer_png_Export`、`calc_png_Export` 或 `impress_png_Export`）导出到 Hub 选定的路径。文档不会被保存、关闭或改变：截图之后，`hasLocation()` 仍然是 `False`，文档仍然是已修改的。桥接程序中没有任何地方调用 `store`、`storeSelf`、`storeAsURL`、`close`、`dispose` 或 `terminate`，如果有，测试就会失败。

- 文件由 LibreOffice 自己的进程写出，使用该进程的创建掩码。随后 Hub 会检查它，并把它放进自己的私有目录，使之成为私有的（权限 `600`）。
- 该类别没有活动文档时没有截图（`screenshot: null`）。
- 包含多个工作表或多页的文档的 PNG 显示什么，尚未确认。

## 错误

| `error.type` | 何时出现 |
|---|---|
| `LibreOfficeUnavailable` | 桥接程序的解释器无法导入 `uno`，或者 LibreOffice 在等待时间内没有接受连接。信息会说明是哪一种 |
| `WrongDocumentType` | 当前文档不属于目标的类别。脚本的任何内容都没有运行 |
| `UnknownFamily` | 请求指明的类别不是桥接程序所服务的。Hub 总是会指明一个，所以这只意味着 Hub 和桥接文件不匹配 |

前两个由桥接程序自己抛出，所以它们的回溯显示的是桥接程序自己的栈帧和桥接文件的路径，而不是脚本的行。应当阅读的是信息。

## 示例

一个 Calc 脚本：在没有打开任何文档时创建文档，写入两个单元格，并返回它写入的内容。它在没有打开文档的情况下按原样运行过，在 LibreOffice 26.8.3.1（Debian 13 backports 的软件包，不带窗口）中，通过真正的 `libremodular-mcp`；下面的回答是那次运行中 Hub 返回的内容，字段按 Hub 写出的顺序排列。在文档此时已经打开的情况下再次运行，它返回相同的值。

```python
if doc is None:
    doc = desktop.loadComponentFromURL('private:factory/scalc', '_blank', 0, ())
sheet = doc.Sheets.getByIndex(0)
sheet.getCellByPosition(0, 0).setValue(42)
sheet.getCellByPosition(1, 1).setString('hello')
print('wrote A1 and B2')
result = {'sheet': sheet.Name, 'a1': sheet.getCellByPosition(0, 0).getValue(), 'b2': sheet.getCellByPosition(1, 1).getString()}
```

```json
{
  "app": "libreoffice-calc",
  "artifacts": [],
  "duration_ms": 328,
  "error": null,
  "result": {
    "a1": 42.0,
    "b2": "hello",
    "sheet": "Sheet1"
  },
  "status": "ok",
  "stderr": "",
  "stdout": "wrote A1 and B2\n",
  "truncated": false
}
```

随后的 `get_state` 在 `state` 下返回：

```json
{
  "active": {"sheets": [{"last_column": 1, "last_row": 1, "name": "Sheet1"}]},
  "documents": [{"family": "calc", "title": "Untitled 1"}]
}
```

## 局限

- **在版本为 `unknown` 期间会重新读取它。** 桥接程序在启动时读取版本，并只尝试一次，不等待。如果 LibreOffice 尚未监听，它就报告 `unknown`，并在 Hub 的每次连接（每个请求一次）和每次 `get_state` 时再问一次，直到得到版本；无法导入 API 的警告也随之出现。在一次测试运行中，LibreOffice 启动 1.3 秒之后就在 UNO 上作答；在另一个环境中第一次启动时（缓存是冷的），它在 8 秒后仍未作答，到 14 秒时已经作答。已对 LibreOffice 25.2.3.2 试用：先启动桥接程序，再启动 LibreOffice，然后再次请求状态（`cargo test --test libreoffice_real -- --ignored`）。
- 只有**当前**文档能够访问。当某个类别有多个文档打开时，脚本得到的是 LibreOffice 报告为当前的那一个；其他的列在 `documents` 中，但不会交给脚本。当焦点在另一个窗口（对话框、Basic IDE）上时哪个文档是当前文档，尚未确认。
- 只有 Writer、Calc 和 Impress。Draw、Math 或 Base 文档不属于任何一个类别：它不会被列出，当它是当前文档时，任何目标的脚本都会被 `WrongDocumentType` 拒绝。
- 描述一个非常大的 Writer 文档，要通过 UNO 逐个统计它的段落；所需时间只受 Hub 的时限限制。
- Hub 的脚本防护是防备意外的启发式方法，不是沙箱。它看不到 LibreOffice 的保存、导出和关闭功能、作为函数参数传递的路径，也看不到程序直接与 UNO 端口交谈所做的任何事。
- 桥接程序一次只服务一个连接，三个目标合计一次只运行一个脚本。Hub 为每个请求打开一个连接，并随着回答关闭它；在脚本运行期间到来的客户端得到 `busy`。LibreOffice 的文档对每个客户端都是相同的。
- 不支持 UNO 连接的命名管道变体。
