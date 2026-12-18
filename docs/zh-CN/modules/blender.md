# Blender 模块

**状态：已在 Blender 4.3.2（Debian 13 软件包）中以两种启动方式试用。** 桥接程序是根据 Blender 公开的 Python API（`bpy`）编写的。它既在不带界面启动的 Blender 4.3.2 中运行（`blender --background --python <boot file>`，由启动文件运行桥接程序，然后把主线程交给它，见“启动桥接程序”），也在虚拟 X 显示上带界面运行（`xvfb-run blender --python <bridge file>`），由 Hub 通过 stdio 上的 MCP 驱动。两种情况下，`get_state("hub")` 都把 `blender` 列为已连接，版本为 `4.3.2`；`get_state("blender")` 返回了默认场景（`Cube`、`Light`、`Camera`，帧范围 1 到 250，引擎 `BLENDER_EEVEE_NEXT`，选中了 `Cube`）；下面的示例返回了 `{"object": "Generated triangle", "objects": 4}`，之后对象列表有四项；一个抛出异常的脚本返回了它的回溯，行号正确；一个构建立方体并用 `bpy.ops.render.render` 以 128 × 128 渲染它的脚本返回 `ok` 并写出了 PNG（不带界面为 0.7 秒，在虚拟显示上带界面为 27 秒，那里 EEVEE 用软件渲染）。只读取或编辑场景的调用，不带界面耗时 1 毫秒，带界面约 70 毫秒（定时器每 50 毫秒查看一次）。那些运行没有包括：从操作员打开的界面的 *Scripting* 工作区控制台启动桥接程序，以及带界面的无显示会话。

## 它做什么

Hub 以 `tcp` 模式连接 Blender。桥接程序在 Blender 的 Python 内部运行，只监听 `127.0.0.1`，并运行 Hub 发来的脚本：

- `execute_script` 在 Blender 内部运行一个完整的 Python 脚本，并返回它打印的内容、它的 `result` 变量的值，以及它失败时 Python 自己的回溯。
- `get_state` 返回活动场景、它的对象、选中的对象、帧范围和渲染引擎。并附上场景的一次渲染作为截图（见“截图”）。

桥接程序是生成的文件 `bridges/generated/blender_bridge.py`：公共内核（`bridges/_core.py`）加上 Blender 适配器（`bridges/adapters/blender.py`），由 `python3 scripts/build_bridges.py` 组装。它只使用 Python 标准库，在 Python 3.9 或更高版本上加载。它不持有令牌：启动时读取令牌文件。

软件包把同一个文件安装为 `/usr/share/libremodular-mcp/bridges/blender_bridge.py`。下面的命令先写克隆中的桥接文件，再写软件包中的那个。

## 启动桥接程序

桥接程序从不自行启动：操作员每次都手动启动它。

1. 如果令牌还不存在，创建一次：

   ```sh
   libremodular-mcp init
   ```

2. 在 Hub 的配置 `~/.config/libremodular-mcp/config.toml` 中启用 Blender：

   ```toml
   [apps.blender]
   enabled = true
   mode = "tcp"
   port = 9303
   ```

3. 带着桥接程序启动 Blender。为了建立连接，桥接程序读取两个环境变量：

   | 变量 | 默认值 |
   |---|---|
   | `LIBREMODULAR_BRIDGE_PORT` | `9303` |
   | `LIBREMODULAR_TOKEN_PATH` | `$XDG_CONFIG_HOME/libremodular-mcp/token`，或者 `~/.config/libremodular-mcp/token`（当 `XDG_CONFIG_HOME` 未设置或为相对路径时） |

   使用 `init` 和上面配置的默认值时，不需要设置任何东西。可以让 Blender 在启动时带着界面运行这个文件：

   ```sh
   LIBREMODULAR_BRIDGE_PORT=9303 \
   LIBREMODULAR_TOKEN_PATH=/home/alice/.config/libremodular-mcp/token \
   blender --python /home/alice/LibreModular-MCP/bridges/generated/blender_bridge.py
   ```

   使用已安装的软件包时：

   ```sh
   LIBREMODULAR_BRIDGE_PORT=9303 \
   LIBREMODULAR_TOKEN_PATH=/home/alice/.config/libremodular-mcp/token \
   blender --python /usr/share/libremodular-mcp/bridges/blender_bridge.py
   ```

   或者，在已经打开的 Blender 中，从 *Scripting* 工作区的 Python 控制台运行它：

   ```python
   exec(open("/home/alice/LibreModular-MCP/bridges/generated/blender_bridge.py", encoding="utf-8").read())
   ```

   使用已安装的软件包时：

   ```python
   exec(open("/usr/share/libremodular-mcp/bridges/blender_bridge.py", encoding="utf-8").read())
   ```

   这些变量也可以在该控制台中、在上面那一行之前，通过 `os.environ` 设置：桥接程序在它的文件运行时读取它们。

4. 桥接程序在 Blender 的错误流上写一行（即启动 Blender 的那个终端），当控制台重定向该流时，也会写在控制台中：

   ```text
   LMM bridge listening on 127.0.0.1:9303
   ```

   如果令牌文件是符号链接、属于另一个用户、组或其他人可读或可写、不是普通文件，或者其中不是由 `libremodular-mcp init` 生成的令牌，桥接程序就拒绝启动。要停止它，请在运行该文件的控制台中运行 `stop()`，或者退出 Blender。

不带界面启动时（`blender --background --python ...`），Blender 在文件运行完毕后立即退出，桥接程序也随之结束。要让它保持运行，请从一个启动文件运行桥接文件，再由该启动文件通过调用 `serve_main_thread()` 把主线程交给桥接程序：

```python
import runpy

runpy.run_path("/home/alice/LibreModular-MCP/bridges/generated/blender_bridge.py")[
    "serve_main_thread"
]()
```

使用已安装的软件包时：

```python
import runpy

runpy.run_path("/usr/share/libremodular-mcp/bridges/blender_bridge.py")[
    "serve_main_thread"
]()
```

`serve_main_thread()` 在桥接程序停止时返回（`stop()`），如果您传入 `serve_main_thread(seconds=600)`，则在 `seconds` 之后返回，或者在按 Ctrl+C 时返回；随后 Blender 退出。在这种模式下没有定时器运行，所以由这个调用在主线程中运行脚本，就像 Blender 自己的命令行所做的那样。一个只是休眠而不调用它的启动文件，能让桥接程序保持运行，但脚本会在桥接程序的网络线程中运行，在那里 `bpy.ops.render.render` 可能会挂起（见“渲染”）。

要从模型一侧检查连接，请以目标 `hub` 调用 `get_state`：Blender 被列出，带有 `connected: true` 和 Blender 报告的版本。

## 更新桥接程序

Blender 运行的是启动时加载的桥接程序：更新克隆或软件包并不会改变正在运行的桥接程序。`hub` 上的 `get_state` 会显示 `bridge_version`；这里所描述的桥接程序是版本 `2`。Hub 仍然可以驱动版本 `1` 的桥接程序，但当那个桥接程序为一个客户端服务时，另一个客户端得到的是 `unavailable` 而不是 `busy`，而且它的脚本收不到 `LMM_SHARED_DIR`。更新之后：

1. 退出 Blender，这会结束正在运行的桥接程序。
2. 如果您把 `blender_bridge.py` 复制到了别处，请用新文件替换那份副本。克隆把它放在 `bridges/generated/` 中，软件包把它安装在 `/usr/share/libremodular-mcp/bridges/` 中。
3. 按“启动桥接程序”中的做法，重新启动 Blender 和桥接程序。
4. 对 `hub` 调用 `get_state`，检查 `bridge_version` 是 `2`。

## 脚本能看到什么

每个脚本都在一个全新的命名空间中运行，其中包含：

| 名称 | 它是什么 |
|---|---|
| `bpy` | Blender 的 Python 模块 |
| `LMM_WORK_DIR` | Hub 为这个应用的文件准备的私有目录 |
| `LMM_SHARED_DIR` | 同一个客户端的各个应用共用的目录，用来把文件从一个应用传给另一个应用 |

- 脚本以名称 `<libremodular>` 编译：回溯中的行号就是脚本的行号。
- 脚本打印的内容会在 `stdout` 和 `stderr` 中返回。把 `result` 设为 JSON 能够表示的值，就可以把它返回；任何其他值都会返回 `null`，并在 `stderr` 后附加一条警告。
- 脚本运行期间创建的文件是私有的（创建掩码 `077`）。
- `bpy` 必须在 Blender 的主线程中使用。当桥接文件带着界面在 Blender 的主线程中运行时，适配器会在那里注册一个持久的定时器（`bpy.app.timers.register`），它每 50 毫秒查看一次排队的脚本并运行它们；连接线程等待结果。在后台模式下，当主线程位于 `serve_main_thread()` 之内时，脚本在主线程中运行（见“启动桥接程序”）。否则（独立的 `bpy` 包、从另一个线程启动的桥接程序，或者从不调用 `serve_main_thread()` 的启动文件），没有任何东西会去运行排队的脚本，所以脚本直接在桥接程序的线程中被调用。两条路径都已在 Blender 4.3.2 中运行过（见上面的状态）。
- 一个永不返回的脚本会阻塞 Blender 的主线程；Hub 回答 `timeout`，然后在脚本结束之前回答 `busy`，并且在此期间绝不发送第二个脚本。
- 操作符（`bpy.ops`）取决于它们运行时所处的上下文；从定时器中运行时没有活动区域。`bpy.ops.mesh.primitive_cube_add` 和 `bpy.ops.render.render` 在后台模式下运行过（见“渲染”）；`bpy.ops.render.render` 也在虚拟显示上带界面运行过。其他任何操作符都没有试过：数据 API（`bpy.data`）不依赖上下文。
- 在无界面时，脚本中的 `bpy.context.object` 抛出了 `AttributeError`（Blender 4.3.2）：请读取 `bpy.context.view_layer.objects.active`。

## 版本

`app_version` 是 `bpy.app.version_string` 的第一个词，例如 `4.3.2`；名为 `4.2.3 LTS` 的长期支持版本读作 `4.2.3`。没有 `bpy` 时它是 `unknown`。

## 状态

`get_state("blender")` 在 `state` 下返回：

| 键 | 内容 |
|---|---|
| `scene` | 活动场景的名称（`bpy.context.scene`），没有场景时为 `null` |
| `objects` | 场景的每个对象：`name`、`type`（例如 `MESH`、`CAMERA`、`LIGHT`） |
| `selected_objects` | 选中对象的名称；位于活动视图层之外的对象视为未选中 |
| `frame_range` | 场景的 `start` 和 `end` 帧，没有场景时为 `null` |
| `render_engine` | 场景的渲染引擎，例如 `CYCLES`，没有场景时为 `null` |

场景和对象的名称属于文档内容：它们按原样返回，从不被解释，无论它们说了什么。

当无法导入 `bpy` 时（文件是在 Blender 之外运行的），`state` 为 `{}`，`app_version` 为 `unknown`，`warnings` 会说明这一点。

## 截图

`screenshot` 是从活动场景的相机、在当前帧做出的一次渲染，长边最多 640 像素。桥接程序只把场景写入截图旁边的一个临时文件，由第二个 Blender 渲染它，启动参数为 `--background --factory-startup --disable-autoexec`；之后删除临时文件。打开着的会话不受影响：它的设置、文件、未保存标记和上一次渲染的图像都保持原样，第二个 Blender 计算时它的界面也不会卡住。

- 渲染用处理器上的 Cycles 完成，16 个采样，即使场景用的是 EEVEE 也一样：EEVEE 在第一次渲染时编译着色器（新配置文件中需 29 秒），接近 Hub 等待的 30 秒。设置为 Workbench 的场景用 Workbench 渲染。
- 处于编辑模式的物体按您看到的样子绘制，已绘制但尚未保存的图像也一样，总量最多 4096 x 4096 像素；更大的图像按上次保存的样子绘制。
- 合成器和序列编辑器是关闭的，因此任何文件输出节点都不会写入内容。
- 由于第二个 Blender 的那两个参数，文件中保存的脚本（包括 Python 驱动器）和插件在截图中不会运行：依赖它们的部分可能与您自己的渲染不同。
- 场景没有活动相机，或渲染超过 20 秒，会得到 `screenshot: null`，原因写在 `warnings` 中。

用默认场景和新的配置文件，`get_state("blender")` 连同截图在无界面时用时 1.6 秒，在虚拟屏幕上带界面时用时 1.8 秒（Blender 4.3.2，一台 32 线程的电脑）。如果只想读取状态而不要截图，请用 `LIBREMODULAR_BLENDER_CAPTURE=0` 启动 Blender。已经在运行的 Blender 保留它加载过的桥接程序：更新后请重新启动它才能得到截图。从脚本渲染的做法见下文。

## 延时视频

桥接程序可以保留一次建模的各个步骤，并把它们做成视频。只有操作者能开启它：启动 Blender 时把 `LIBREMODULAR_BLENDER_TIMELAPSE` 设为一个绝对路径的目录，有无界面都可以：

```sh
LIBREMODULAR_BLENDER_TIMELAPSE=/home/alice/Videos/timelapse \
blender --python /home/alice/LibreModular-MCP/bridges/generated/blender_bridge.py
```

这个变量只在桥接程序启动时读取一次：脚本既不能开启它，也不能改变它的位置。每个脚本成功后，桥接程序把活动场景的一份副本写入该目录下一个新的 `session-<date>-<time>-<suffix>` 文件夹，每次启动桥接程序对应一个文件夹。它从不替换或删除任何副本：它们会一直占用磁盘，直到您自己删除。

视频按需制作。用一个单独的脚本请求图像：

```python
result = lmm_timelapse(LMM_SHARED_DIR)
```

它立即返回 `frames`（一个新文件夹）和 `steps`。然后第二个 Blender 渲染每个步骤，使用处理器上的 Cycles（32 个采样）或 Workbench，长边 1280 像素，全部使用**同一台相机**：取最后一步相机的方向和焦距（没有相机时为四分之三视角），对准最后这一步中所有可见的物体取景。调用 `get_state("blender")`，直到 `state.timelapse.render.status` 为 `done`（或 `failed`，并带有 `error`）。与前一张完全相同的图像不会保留：只读取场景的脚本不会增加任何画面。随后用 `ffmpeg` 引擎合成，使用 `frames` 给出的文件夹：

```python
import json
video = ffmpeg("-framerate", 2, "-i", "/run/user/1000/libremodular-mcp/shared/timelapse-a1b2c3d4/frame_%04d.png",
               "-c:v", "libx264", "-pix_fmt", "yuv420p", output="timelapse.mp4")
print("LMM_RESULT: " + json.dumps(video))
```

- 如果只想对某些物体取景，请写出它们的名称：`lmm_timelapse(LMM_SHARED_DIR, objects=["Vase"])`。当地面或背景会让主体显得很小时很有用。
- 如果某一步中有东西比成品还大，它可能超出画面。
- 第二个 Blender 带有与截图相同的两个参数：文件中保存的脚本和插件在其中不会运行。
- 场景引用的文件（纹理、链接库）是在渲染图像时读取的，而不是在保留步骤时。
- 图像和视频位于 `LMM_SHARED_DIR` 中，注销时 Linux 会清空它：请把要保留的内容复制出来。
- `state.timelapse` 包含 `folder`（会话文件夹）、`steps` 和 `render`。未设置该变量时没有这个键。
- 已在 Debian 13 的 Blender 4.3.2 上试用过（有界面和无界面），也已在 Windows 11 的 Blender 5.3.1 上通过已安装的 Hub 试用过（窗口打开，以及在后台，即 `blender -b` 加一个启动文件）：保存了五个步骤（读取 `LMM_SHARED_DIR` 算一步），四张 1280 × 720 的图像（什么都没改变的那张不保留），场景保持原样，并生成了由四张图像组成的 MP4；`objects=["Cube"]` 同样可用，不匹配任何对象的名称会报告为 `RuntimeError: no visible geometry named absent`。
- 在 Windows 上，Hub 的 `ffmpeg` 引擎回答 `unavailable`（它只在自己的沙箱内运行，而 Windows 没有沙箱）。请用 `ffmpeg` 程序本身合成视频，输入 `frames` 给出的文件夹：`ffmpeg -framerate 2 -i <frames>\frame_%04d.png -c:v libx264 -pix_fmt yuv420p timelapse.mp4`。它可以不用管理员权限安装（`winget install --id Gyan.FFmpeg -e --scope user`）。打印 `LMM_SHARED_DIR` 即可读到该文件夹：它位于 Hub 的运行目录之下。
- 只读取场景的第一个脚本（例如打印 `LMM_SHARED_DIR` 的那个）会把起始场景保留为第一张图像：使用 `objects=[...]` 时，这个场景可能比最终的对象更大而超出画面。

## 渲染

当主线程运行脚本时，`bpy.ops.render.render(write_still=True)` 能通过桥接程序工作：带界面时（靠定时器），以及在 `blender -b` 中启动文件调用 `serve_main_thread()` 时（见“启动桥接程序”）。在 Blender 4.3.2 中，用默认引擎（`BLENDER_EEVEE_NEXT`）对一个立方体做 128 × 128 的渲染，每次以这种方式试用，都在 0.6 到 0.9 秒内返回 `ok`（11 次运行，有无显示变量，以及在 CPU 负载下），之后 `get_state("blender")` 也作了回答。只是休眠的启动文件会让脚本留在桥接程序的网络线程中。在那里，同样的渲染在 23 次运行中有 22 次于 0.6 到 0.9 秒内返回，有一次始终没有返回：Hub 在 30 秒后回答 `timeout`，然后是 `busy`。Blender 不支持在主线程之外使用 `bpy.ops`，所以那个线程在任何一次渲染时都可能挂起；让脚本在主线程中运行就消除了原因。请把 `filepath` 设在 `LMM_WORK_DIR` 之下。

在新的配置文件中，第一次渲染很慢。五个新的配置文件，第一次 128 × 128 渲染耗时 30.0 到 30.7 秒，之后的渲染耗时 0.12 到 0.13 秒。Hub 的默认时限是 30 秒：五次首次渲染中有四次返回 `ok`，一次返回 `timeout`，之后的调用在它结束之前得到 `busy`。请在 `config.toml` 的 `[hub]` 一节中提高 `default_timeout_s`，或者在模型运行之前先手动渲染一次。

对于由 `bpy` 驱动、按像素来评判的渲染，在 Workbench 引擎中（在 Blender 4.3.2 中测得，每一点都是一次没有报错却渲染错了的结果）：

- `scene.display.shading.color_type = "OBJECT"` 读取 `object.color`，默认是白色：一切都渲染成白色。请使用 `"MATERIAL"`。
- `material.diffuse_color` 是线性的。写入 `#c4553a` 的 sRGB 值会渲染成 `#E39C83`。赋值之前，请把每个通道从 sRGB 转换为线性。
- Workbench 渲染的背景保持主题的灰色（`srgba(64,64,64,1)`），即使指定了世界颜色也是如此；`background_type = "WORLD"` 什么也不改变，而 `"CUSTOM"` 在后台模式下会失败。请在透明的胶片上渲染，事后再合成背景（`magick render.png -background "#f4efe8" -alpha remove -alpha off`）。
- 在 `obj.scale` 之后设置的倒角会被缩放覆盖。请先把缩放应用到网格上（`bpy.ops.object.transform_apply(scale=True)`），再添加倒角。
- 透明的 PNG 在以白色合成的查看器中读起来是空白的：请根据合成后的图像来评判渲染，并用直方图读取真实的颜色（`magick render.png +dither -colors 6 -format %c histogram:info:`）。

在默认引擎中（`BLENDER_EEVEE_NEXT`，在 Blender 4.3.2 中测得），新场景的视图变换是 `AgX`，它会在输出 PNG 的过程中改变颜色：写成 `#1c385c` 的世界颜色渲染成了 `#103759`，而脚本的回答是 `ok`。用 `scene.view_settings.view_transform = "Standard"`，同样的背景渲染成了 `#1C385C`。被照亮的表面，无论用什么变换，读到的都不是它材质的颜色。

## 示例

一个用数据 API 向活动场景添加三角形的脚本。在默认场景中按原样运行，它返回 `{"object": "Generated triangle", "objects": 4}`。

```python
mesh = bpy.data.meshes.new("Generated mesh")
mesh.from_pydata([(0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (0.0, 1.0, 0.0)], [], [(0, 1, 2)])
mesh.update()
item = bpy.data.objects.new("Generated triangle", mesh)
bpy.context.scene.collection.objects.link(item)
result = {"object": item.name, "objects": len(bpy.context.scene.objects)}
```

## 局限

- Hub 的脚本防护看不到 Blender 自己的保存和导出功能：脚本可以通过 `bpy.ops.wm.save_as_mainfile` 覆盖文件。防护是防备意外的安全网，不是沙箱。
- 脚本以用户的权限，在 Blender 的 Python 内部运行。
- 桥接程序一次只服务一个连接。Hub 为每个请求打开一个连接，并随着回答关闭它，所以多个客户端可以轮流使用同一个 Blender。脚本运行期间，另一个客户端得到 `busy`。Blender 的文档对每个客户端都是相同的。
- 脚本不能替换已打开的文件。在脚本运行期间，桥接程序拒绝 `bpy.ops.wm.open_mainfile`、`wm.revert_mainfile`、`wm.read_homefile` 和 `wm.read_factory_settings`：调用会抛出 `RuntimeError`（`bpy.ops.wm.open_mainfile cannot run from a bridge script: it ends Blender. Start Blender on the file instead
  (blender -b <file>.blend --python <boot file>).`），Hub 回答 `error`，Blender 保持运行。没有这项拒绝时，这些操作符会结束 Blender 4.3.2（Hub 回答 `unavailable`）。要处理另一个文件，请在该文件上启动 Blender（`blender -b scene.blend --python <boot file>`）。
- Cycles 在 Debian 的 4.3.2 构建中无法降噪：设置 `scene.cycles.use_denoising = True` 时，`bpy.ops.render.render` 抛出 `Failed to denoise, build has no OpenImageDenoise support`。请让它保持 `False`，并提高 `scene.cycles.samples`（在 1360 × 766 像素下 320 个采样，在 CPU 上耗时 5 到 23 秒，两次测量）。
- Workbench 渲染把每个对象都画成实体，无论 `object.display_type` 怎么说：`WIRE` 什么也没改变。带有 `use_replace = True` 的 `WIREFRAME` 修改器会绘制边线。
