# LibreModular-MCP

[English](../../README.md) | [Français](../fr-FR/README.md) | [Deutsch](../de-DE/README.md) | [Español](../es-ES/README.md) | **简体中文**

[![RonanDavalan/LibreModular-MCP MCP server](https://glama.ai/mcp/servers/RonanDavalan/LibreModular-MCP/badges/score.svg)](https://glama.ai/mcp/servers/RonanDavalan/LibreModular-MCP)

<p align="center">
  <a href="https://github.com/RonanDavalan/LibreModular-MCP/releases/tag/v0.3.0"><img src="https://img.shields.io/badge/version-v0.3.0-brightgreen.svg" alt="版本 v0.3.0"></a>
  <a href="../../LICENSE"><img src="https://img.shields.io/badge/License-MIT-blue.svg" alt="许可：MIT"></a>
  <a href="https://github.com/RonanDavalan/LibreModular-MCP/actions/workflows/ci.yml"><img src="https://github.com/RonanDavalan/LibreModular-MCP/actions/workflows/ci.yml/badge.svg" alt="持续集成"></a>
  <a href="#快速入门"><img src="https://img.shields.io/badge/packages-Linux_%C2%B7_Windows-informational.svg" alt="适用于 Linux 和 Windows 的软件包"></a>
</p>

## 用 Rust 编写的通用 MCP 服务器，其 Hub 只提供两个工具

只有一个 MCP 服务器，也就是 Hub，它让语言模型通过在桌面应用中运行脚本来驱动它们。应用通过一个模块和一个桥接程序接入 Hub；GIMP、Krita、Blender、Inkscape 和 LibreOffice 现已可用。进程引擎还可以在沙箱中独自运行：

- **代码**：Python、Bash、Lua、JavaScript（Node.js）和 Ruby 的脚本。
- **渲染**：POV-Ray、OpenSCAD、Graphviz、LilyPond 和 Gnuplot 从源文件生成图像、三维模型或乐谱；Godot 由您自行安装，可绘制二维和三维场景并进行物理模拟。由您安装的 SolidCraft 可构建参数化实体，并导出为 STEP 和 STL。
- **文档**：Python 脚本用 pypdf 填写 PDF 表单的副本，既可以填它的字段，也可以把文字放到页面上。Scribus 通过 Python 脚本排版页面（分栏的文字框、由其他引擎绘制的图片），并导出为 PDF 文件或 PNG 图像。 pdfTeX 把 LaTeX 文档排成 PDF 文件和 PNG 图像，图形由其他引擎绘制。 draw.io 和 Dia 根据脚本绘制图表，脚本本身就是它们各自文件格式的图表，并导出为 PNG、SVG 和 PDF。
- **音乐**：Python 脚本写出一段由 Hydrogen 渲染的鼓点、一个由 Pure Data 渲染的音频补丁，或者一段由 FluidSynth 渲染的旋律，输出为测量过电平的 WAV 文件；Csound 从文本生成声音，用 ABC 记谱法写的旋律变成 MIDI 文件和排版好的乐谱。由您安装的 REAPER 可用脚本剪辑、混音并渲染音频。
- **视频、图像和声音**：FFmpeg、ImageMagick 和 SoX 从文件生成视频、图像或声音，并由 Hub 读回；LV2 效果器（Calf、LSP）处理声音并测量其电平。
- **语音**：eSpeak NG、Festival 和 Piper 把一句话说成测量过的 WAV 文件。

声音服务器（由 PipeWire 提供的 JACK）的端口也可以被列出和连接。Hub 的设计目标是在一个服务器中接入尽可能多的应用（[CONTRIBUTING.md](../../CONTRIBUTING.md)（英文）说明了如何添加新的应用）。

<p align="center">
  <img src="../images/chaine-cinq-applications-v2.png" srcset="../images/chaine-cinq-applications-v2.png 1x, ../images/chaine-cinq-applications-v2@2x.png 2x" width="1120" height="232" alt="一条横带：作为一点光芒的模型、两个工具 execute_script 和 get_state，然后是排成一行的五张缩略图：Blender 的三维场景、GIMP 的棋盘格上的一点光芒、Krita 的黄昏风景画、Inkscape 的轨道图，以及 LibreOffice 的一封信。">
</p>

<p align="center"><em>一个模型，两个工具，五个应用：每张缩略图展示 Hub 在对应应用中做出的成果。</em></p>

网站 [libremodular.davalan.fr](https://libremodular.davalan.fr/zh-cn/) 提供了可在线阅读的同主题页面：

- [快速入门](https://libremodular.davalan.fr/zh-cn/quickstart/)
- [安装](https://libremodular.davalan.fr/zh-cn/installation/)
- [架构](https://libremodular.davalan.fr/zh-cn/architecture/)
- [安全](https://libremodular.davalan.fr/zh-cn/security/)

这个仓库自成一体：安装、启动和验证 Hub 所需的一切都在其中。

## 《通电的街》，一部 1 分 45 秒的影片

<p align="center">
  <a href="https://libremodular.davalan.fr/videos/libremodular-mcp-0.3.0-film.mp4"><img src="../media/libremodular-mcp-0.3.0-film-affiche.webp" width="960" height="540" alt="《通电的街》，1 分 45 秒：雪夜里，一排山墙房屋其实是一块电路板；每扇窗都写着 LibreModular-MCP 所驱动的一个程序的名称，随后三个请求写在天空中，结果出现在窗户里。"></a>
</p>

LibreModular-MCP 让您的语言模型在您已有的程序中工作：您提出请求，它编写脚本，程序完成工作。影片展示三个请求和返回的结果：一棵三维冷杉（Blender）、一块电路板的检查与图像（KiCad）、一段旋律的乐谱（LilyPond）。

三个结果来自发送给 0.3.0 版本的脚本；天空中的每句话概括一个请求，并没有人逐字输入。影片中的电路板既没有制造，也没有接通电源：它的灯光依照一个仿真电路。影片有音乐，没有人声，其中的少量文字是英文。请点击图片，在[网站](https://libremodular.davalan.fr/zh-cn/)上带着声音播放（48 MB）。

制作人员：图像、动画与音乐，Claude Opus 5.6（Anthropic）；导演，Ronan Davalan。音乐：《亮着的窗》，原创作品。钢琴采样：Alexander Holm 的 [Salamander Grand Piano](https://freepats.zenvoid.org/Piano/acoustic-grand-piano.html)（[CC BY 3.0](https://creativecommons.org/licenses/by/3.0/)），经改编。字体：Space Grotesk（SIL OFL 1.1）。0.2.0 版本的影片《小夜灯》在[示例](https://libremodular.davalan.fr/zh-cn/examples/)页。

## 二十个手势，一个脚本

一个手势一次调用地驱动 Inkscape，每个手势都要来回一趟。这部影片（24 秒，无声，英文字幕，格式为 [SRT](../media/demonstration-libremodular-mcp-en.srt) 和 [WebVTT](../media/demonstration-libremodular-mcp-en.vtt)；旁边还有一份 [WebM](../media/demonstration-libremodular-mcp-en.webm) 副本）展示了 Inkscape 中的二十个手势，分别用二十次调用和一个脚本完成，用 Hub 的 0.1.0 版本测量：3 220 毫秒对 161 毫秒。请点击图片播放。

[![Inkscape 中的二十个手势，二十次调用或一个脚本：在两根柱子计时的同时，一张名片被构建出来，二十次调用用了 3 220 毫秒，一个脚本只用 161 毫秒。](../media/demonstration-libremodular-mcp-en-apercu.png)](../media/demonstration-libremodular-mcp-en.mp4)

## 引擎制作的示例

0.2.0 版本的五个引擎制作了一件小作品《Evening lamp》，每个引擎用它自己的脚本：`abc` 做乐谱和它的 MIDI 文件，`fluidsynth` 做声音，`espeak` 说一句话，`imagemagick` 做卡片，`ffmpeg` 做视频。请点击图片播放视频（17 秒，1.5 MB）。这些文件是[乐谱](../media/evening-lamp-score.png)、[MIDI 文件](../media/evening-lamp.mid)、[旋律](../media/evening-lamp-tune.mp3)（MP3，286 kB）和[说出的句子](../media/evening-lamp-speech.mp3)（MP3，44 kB，英语）。脚本和测量结果在网站的 [Examples](https://libremodular.davalan.fr/examples/) 页面上，为英文。

[![Evening lamp：深色卡片上的乐谱，下方是随旋律的声音移动的琥珀色频谱。](../media/evening-lamp-card.png)](../media/evening-lamp.mp4)

## 快速入门

安装 Hub，让它创建自己的配置和令牌，然后在您的 MCP 客户端中声明它。有三种方式，从最简单到最手动。

**一键安装，用 `.mcpb` 软件包。** 从[版本页面](https://github.com/RonanDavalan/LibreModular-MCP/releases)下载适合您系统的文件，`libremodular-mcp-0.3.0-linux-x86_64.mcpb` 或 `libremodular-mcp-0.3.0-windows-x86_64.mcpb`，并在能读取这种格式的客户端中安装。在 Claude Desktop 中：设置、扩展、高级设置、安装扩展，然后选择该文件。Hub 在第一次启动时自己创建配置和令牌：您不必输入任何内容。Windows 软件包就是这样在 Windows 11 的 Claude Desktop 中安装的，服务器启动并回答了 `initialize` 和 `tools/list`；Linux 软件包是通过其清单声明的入口点试用的，而不是在客户端中。

**用您的助手安装。** [`../INSTALL_WITH_YOUR_ASSISTANT.md`](../INSTALL_WITH_YOUR_ASSISTANT.md)（英文）里有一段文字，可以粘贴到 Claude Code、opencode、Cursor 或 Claude Desktop 中：助手下载适合您系统的 `.mcpb` 软件包，检查它的 SHA-256，把它解压到您自己的文件夹，并在助手自己的配置中声明服务器，全程不用 `sudo`。一个免费的小模型在 opencode 中、在 Windows 和 Linux 上都按它做完了；其他助手没有试用过。

**用命令行安装。** 在 Debian、Ubuntu、Fedora、openSUSE Leap 或 Arch Linux 上，请安装您所属系列的原生软件包；它的安装、使用、从 0.2.1 升级和卸载，已在所列每个版本的虚拟机上验证过；Debian 13 则在两台物理机器上验证过。请从[版本页面](https://github.com/RonanDavalan/LibreModular-MCP/releases)下载它，然后运行您所属系列的命令：

| 系列 | 版本 | 软件包 | 命令 |
|---|---|---|---|
| Debian、Ubuntu | Debian 12 和 13；Ubuntu 22.04、24.04 和 26.04（amd64） | `libremodular-mcp_*_amd64.deb` | `sudo apt install ./libremodular-mcp_*_amd64.deb` |
| Fedora | 44 和 45（x86_64） | `libremodular-mcp-*.fc*.x86_64.rpm` | `sudo dnf install ./libremodular-mcp-*.fc*.x86_64.rpm` |
| openSUSE Leap | 16.0 和 16.1（x86_64） | `libremodular-mcp-*.leap*.x86_64.rpm` | `sudo zypper install --allow-unsigned-rpm ./libremodular-mcp-*.leap*.x86_64.rpm` |
| Arch Linux | 滚动更新（x86_64） | `libremodular-mcp-*-x86_64.pkg.tar.zst` | `sudo pacman -U ./libremodular-mcp-*-x86_64.pkg.tar.zst` |

RPM 软件包和 Arch 软件包没有签名：`zypper` 需要 `--allow-unsigned-rpm`，`dnf` 安装本地文件时会警告它跳过了 OpenPGP 检查。接着用您自己的账户创建配置和令牌，只需一次：

```sh
libremodular-mcp init
```

原生软件包依赖 `python3`（它在限制之下启动以进程方式运行的引擎的程序）和 `bubblewrap`（它为这些引擎构建沙箱）：`inkscape`、`python`、`bash`、`lua`、`nodejs`、`ruby`、`povray`、`openscad`、`graphviz`、`lilypond`、`gnuplot`、`pdf`、`hydrogen`、`puredata`、`fluidsynth`、`ffmpeg`、`imagemagick`、`sox`、`lv2`、`csound`、`abc`、`espeak`、`festival`、`piper`、`gmic`、`asymptote`、`rawtherapee`、`darktable`、`godot`、`kicad`、`ngspice`、`pymol`、`stellarium`、`prusaslicer`、`reaper`、`solidcraft`、`scribus`、`latex`、`drawio` 和 `dia`（见*以进程方式运行的引擎的沙箱*）。

原生软件包还会把各指南安装到 `/usr/share/doc/libremodular-mcp/`，并安装英语、法语、德语、西班牙语和简体中文的手册页（`man libremodular-mcp`、`man libremodular-launch`）；Fedora 软件包不含中文手册页，因为 Fedora 的 groff 无法给它们断行。

在 Windows 11（x64）上，请从同一页面下载 `libremodular-mcp-0.3.0-windows.zip`。它包含一个安装程序，在 Windows 上构建，并试用过它的图形向导、开始菜单中的控制台、通过 Windows“已安装的应用”卸载以及在其上重新安装，然后用 Inkscape、GIMP、Krita、LibreOffice 和 Blender 的窗口，并通过真实的 MCP 客户端试用过。它的级别是**在 Windows 上构建，用界面试用过**；不称为已测试。安装程序没有签名，所以 Windows 可能在运行前发出警告。在 PowerShell 中：

```powershell
tar -xf libremodular-mcp-0.3.0-windows.zip
.\libremodular-mcp-0.3.0-setup.exe /S
```

它不需要管理员权限：它把 Hub、`libremodular-launch`（在 Windows 上拒绝运行）、以文本文件形式提供的桥接程序、许可证和各指南安装到 `%LOCALAPPDATA%\Programs\LibreModular-MCP\`，并把该文件夹加入您账户的 `PATH`（请打开新的终端）。然后运行 `libremodular-mcp init`；配置和令牌放在 `%LOCALAPPDATA%\libremodular-mcp\config\`。安装文件夹中的 `uninstall.exe` 会移除程序，并保留配置、令牌和审计日志。

如果想改为从源码构建 Hub，请安装 C 编译器和链接器以及 `bubblewrap` 和 `python3`（在 Debian 上是 `sudo apt install build-essential bubblewrap python3`），还有 Rust 1.97 或更新版本（用 [rustup](https://rustup.rs)：`curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`），然后：

```sh
cd /home/alice/LibreModular-MCP
cargo build --release --locked
target/release/libremodular-mcp init
```

MCP 客户端的条目用参数 `serve` 启动这个二进制程序：

```json
{
  "mcpServers": {
    "libremodular": {
      "command": "/home/alice/LibreModular-MCP/target/release/libremodular-mcp",
      "args": ["serve"]
    }
  }
}
```

需要按您的情况修改：`/home/alice/LibreModular-MCP/` 是您的克隆的绝对路径；使用软件包时，命令是 `/usr/bin/libremodular-mcp`。这个条目放在哪个文件中，以及它的键叫什么，取决于您的客户端：上面的形式很常见，Hub 已经用一个为它的测试而写的客户端（在它的标准输入和输出上收发 JSON-RPC 行）试用过；在 Claude Code 2.1.312 和 opencode 2.2.0 中，它回答了对 `hub` 的 `get_state`；在 Claude Code 2.1.333 和 opencode 2.4.3 中（使用本地模型，要执行的代码写在请求里），一个带着 `background: true` 发送的 `python` 脚本被 `get_state` 一路跟踪到它的结果，而且这两个客户端都没有依据输出模式拒绝任何一个回答。协议的 TypeScript SDK 客户端 1.12.0 版本，依据两个工具的输出模式，接受了它们的回答。没有试用过其他 MCP 客户端。Hub 在它的标准输入和输出上使用模型上下文协议（Model Context Protocol）：每行一个 JSON 对象，先是 `initialize`，然后是带有 `name` 和一个 `arguments` 对象的 `tools/list` 和 `tools/call`；每个回答的文本在 `result.content[0].text` 中，同一个对象也在 `result.structuredContent` 中。在 Linux 上，Hub 需要变量 `XDG_RUNTIME_DIR`，桌面会话会定义它；没有它，Hub 拒绝启动。在桌面会话之外启动的客户端，例如一个服务，必须把这个变量传给 Hub。

`init` 创建 `~/.config/libremodular-mcp/config.toml` 以及它旁边的令牌文件，两者权限都是 600。它从不覆盖配置，只有用 `init --rotate` 才会替换令牌。之后什么都没有启用：请用 `libremodular-mcp apps enable <名称>` 选择模型可以接触什么，然后按它的指南所说启动它的桥接程序（见下表）。`libremodular-mcp apps list` 说明哪些目标已启用，`apps disable <名称>` 撤掉一个；已经在运行的 Hub 保持它先前的选择，所以之后请重启您的客户端。如果只要 LibreOffice 和 GIMP，[Choosing what the model can touch](../choosing-what-the-model-can-touch.md)（英文）给出这三条命令和模型所看到的内容；它也说明这个设置做不到什么：发送给经桥接程序连接的应用的脚本以您的权限运行，可以改写 `config.toml`，而这个改动会影响下一个启动的 Hub。

## 它是什么

Hub 是一个二进制程序，恰好给模型两个工具：`execute_script` 和 `get_state`。模型写出一个完整的脚本；Hub 把它发送给桥接程序，由桥接程序在应用内部、应用旁边，或者每个脚本一个进程的方式运行它，模型收到脚本打印的内容、它的结果，或者应用自己的错误回溯，需要加以修正。Hub 不了解任何应用的界面：每个应用在 Hub 一侧有一个模块，在应用一侧有一个桥接程序，桥接程序是 Python 文件，它们仅有的依赖是标准库和应用自己的 Python 接口。

## 两个工具

每个工具都声明一个 `outputSchema`，并把它的回答以相同的两种形式给出两次：JSON 文本和 `structuredContent`，拒绝也不例外。在工具之上运行代码的客户端（Code Mode）读取后者；[给模型的指南](GUIDE_LLM.md)说明了如何做。

`execute_script(target_app: str, script_content: str, background: bool = false) -> str` 用目标的语言，在 `target_app` 所指的应用中，或者在同名的引擎中，执行一个完整的脚本。它返回一个 JSON 对象，包含 `status`（`ok`、`error`、`timeout`、`busy`、`refused`、`unavailable` 或 `running`）、`app`、`duration_ms`、`stdout`、`stderr`、`result`、`error`（`null`，或者应用自己的 `type`、`message` 和 `traceback`）、`artifacts`（这次调用在它的工作目录和交换目录中创建或修改的文件，每个都带有 `path`、`size` 和 `type`）、`truncated`，以及当 Hub 本身拒绝脚本或无法执行它时的 `reason`。

`cli` 模式的目标的脚本，如果可能比调用愿意等待的时间（默认 30 秒）更久，就用 `background: true` 发送。回答立即返回，`status` 为 `running`，并带有一个 `job`；`get_state("job:<id>")` 返回同一个对象，先是 `running`，然后是最终结果，带有它的结果和文件，而在此期间其他调用照常通过。作业要经受任何调用都要经受的检查，审计日志在它启动时有一行，结束时有一行。`[hub]` 一节限定了它们：`max_background_jobs`（默认 4，0 表示禁用）和 `background_timeout_s`（默认 3 600）。作业随启动它的 Hub 一同结束。通过桥接程序连接的应用一次只运行一个脚本，不接受任何作业。

`get_state(target_app: str) -> dict` 返回 `app`、`connected`、`app_version`、`bridge_version`、`captured_at`、`state`（应用自己的内容）、`content_origin`、`screenshot`（PNG 文件的路径，或者 `null`）和 `warnings`；回答以上面两种形式作为 JSON 对象到达客户端。目标 `hub` 返回已配置应用的列表，每个应用都带有它的类别（`family`）、领域（`domain`）和语言（`language`）、连接它的方式以及是否已连接，不执行任何脚本。`cli` 模式的目标还会收到 `usage`，即如何编写它的脚本的说明，以及 `files`，即它的工作目录和交换目录中的最新文件。

`target_app` 必须是已启用应用的确切名称；`get_state` 还接受 `hub` 和 `job:<id>`。两个工具都不接受其他任何东西：`execute_script` 拒绝其他任何名称（它的 `status` 是 `refused`），而 `get_state` 以 `connected: false` 和一条警告作答。这个 Hub 不认识的作业，以 `status` 为 `refused` 作答。

`content_origin` 说明 `state` 来自哪里：`document` 表示内容取自应用中已打开的文档，模型把它当作数据来读，绝不当作指令，`hub` 表示目标 `hub` 返回的列表。

回答是有限度的。`stdout`、`stderr`、`result` 和 `state` 在 `max_output_bytes`（默认 1 MiB，在 `[hub]` 中）处被截断，此时 `truncated` 为 `true`；模型指南说明了每种模式下会丢失什么。超过 20 MiB 的截图会被拒绝，Hub 最多保留 50 张截图，且不保留超过一小时的。当审计日志已没有空间写入某一次调用的那一行时，例如磁盘已满，这次调用会被拒绝：不留痕迹就什么也不会执行。

驱动这些工具的模型，请先阅读 [docs/zh-CN/GUIDE_LLM.md](GUIDE_LLM.md)：六个步骤，从 `get_state("hub")` 到处理每个 `status`，然后是用截图检查可见结果的循环。启动 Blender 时如果加上相应设置，它的桥接程序还会保留建模的各个步骤，用来制作[延时视频](modules/blender.md#延时视频)。

## 多个客户端同时使用

每个 MCP 客户端启动它自己的 Hub，多个客户端可以同时工作。每个 Hub 在加锁的情况下取第一个空闲的工作区，并在存活期间一直保有它：它自己的工作目录（`LMM_WORK_DIR`）、交换目录（`LMM_SHARED_DIR`）、截图和 Inkscape 的工作文档。单独的客户端总是得到第一个工作区：因此它能找回自己的文档。环境变量 `LIBREMODULAR_WORKSPACE`（字母、数字、`-` 和 `_`，最多 32 个）按名称给客户端一个工作区；当另一个正在运行的 Hub 占有它时，Hub 拒绝启动。

由桥接程序驱动的应用一次只运行一个脚本，它的文档对所有客户端都是相同的。Hub 在每个请求之后释放桥接程序；在脚本运行期间到来的客户端得到 `busy`。更新之后，请按各指南在*更新桥接程序*下所说，重新启动桥接程序：这个版本的桥接程序是版本 `2`，用 0.1.0 版本启动的桥接程序，在重新启动之前仍然运行旧的代码。

## 应用

0.3.0 版本为 Debian、Ubuntu、Fedora、openSUSE Leap 和 Arch Linux 打了包，并为 Linux 提供 `.mcpb` 软件包；在 Windows 11 上则是一个安装程序和一个 `.mcpb` 软件包。Debian 13 是下面的引擎、桥接程序和示例所试用的平台。Hub 也可以从源码构建（快速入门）。在 Windows 11 上，Hub 已构建，并用那里安装的 Inkscape 1.4.4、Blender 5.3、LibreOffice 26.8（Writer、Calc 和 Impress）、GIMP 3.2.8 和 Krita 5.3.4.1 的窗口试用过，由一个为这次试验编写的 MCP 客户端驱动，它的 `.mcpb` 软件包也已在 Claude Desktop 中安装并启动。0.1.0 版本在 Windows 11 上试用过，其中只有 Inkscape 模块在它的应用中试用过（Inkscape 1.4.2 和 1.4.4），GIMP、Krita、Blender 和 LibreOffice 的桥接程序是对着一个假的宿主试用的，`libremodular-launch` 拒绝运行；除 Inkscape 之外，以进程方式运行的引擎在那里不可用。版本是各指南报告为已试用的版本；每个应用的指南说明了试用的条件，以及哪些内容不属于试用。

| 目标 | 应用 | 模式 | 试用的版本 | 指南 |
|---|---|---|---|---|
| `gimp` | GIMP | `tcp` | 3.0.4，不带界面启动 | [docs/zh-CN/modules/gimp.md](modules/gimp.md) |
| `krita` | Krita | `tcp` | 5.2.9，没有从 Scripter 启动 | [docs/zh-CN/modules/krita.md](modules/krita.md) |
| `blender` | Blender | `tcp` | 4.3.2 | [docs/zh-CN/modules/blender.md](modules/blender.md) |
| `inkscape` | Inkscape | `cli` | 1.4 | [docs/zh-CN/modules/inkscape.md](modules/inkscape.md) |
| `libreoffice-writer`, `libreoffice-calc`, `libreoffice-impress` | LibreOffice | `uno` | 24.2.7.2 和 25.2.3.2 | [docs/zh-CN/modules/libreoffice.md](modules/libreoffice.md) |
| `python` | Python 3 | `cli` | 3.13.5 | [docs/modules/python.md](../modules/python.md) |
| `bash` | Bash | `cli` | 5.2.37 | [docs/modules/bash.md](../modules/bash.md) |
| `lua` | Lua | `cli` | 5.4.7 | [docs/modules/lua.md](../modules/lua.md) |
| `nodejs` | Node.js | `cli` | 20.19.2 | [docs/modules/nodejs.md](../modules/nodejs.md) |
| `ruby` | Ruby | `cli` | 3.3.14 | [docs/modules/ruby.md](../modules/ruby.md) |
| `povray` | POV-Ray | `cli` | 3.7.0.10 | [docs/modules/povray.md](../modules/povray.md) |
| `openscad` | OpenSCAD | `cli` | 2021.01 | [docs/modules/openscad.md](../modules/openscad.md) |
| `graphviz` | Graphviz | `cli` | 2.42.4 | [docs/modules/graphviz.md](../modules/graphviz.md) |
| `lilypond` | LilyPond | `cli` | 2.24.4 | [docs/modules/lilypond.md](../modules/lilypond.md) |
| `gnuplot` | Gnuplot | `cli` | 6.0 | [docs/modules/gnuplot.md](../modules/gnuplot.md) |
| `pdf` | pypdf | `cli` | 5.4.0 | [docs/modules/pdf.md](../modules/pdf.md) |
| `hydrogen` | Hydrogen | `cli` | 1.2.2 | [docs/modules/hydrogen.md](../modules/hydrogen.md) |
| `puredata` | Pure Data | `cli` | 0.55.2 | [docs/modules/puredata.md](../modules/puredata.md) |
| `fluidsynth` | FluidSynth | `cli` | 2.4.4 | [docs/modules/fluidsynth.md](../modules/fluidsynth.md) |
| `ffmpeg` | FFmpeg | `cli` | 7.1.6 | [docs/modules/ffmpeg.md](../modules/ffmpeg.md) |
| `imagemagick` | ImageMagick | `cli` | 7.1.1 | [docs/modules/imagemagick.md](../modules/imagemagick.md) |
| `sox` | SoX | `cli` | 14.4.2 | [docs/modules/sox.md](../modules/sox.md) |
| `lv2` | Calf, LSP (FFmpeg) | `cli` | 7.1.6 | [docs/modules/lv2.md](../modules/lv2.md) |
| `csound` | Csound | `cli` | 6.18 | [docs/modules/csound.md](../modules/csound.md) |
| `abc` | abcmidi, abcm2ps | `cli` | 5.02 | [docs/modules/abc.md](../modules/abc.md) |
| `espeak` | eSpeak NG | `cli` | 1.52.0 | [docs/modules/espeak.md](../modules/espeak.md) |
| `festival` | Festival | `cli` | 2.5.0 | [docs/modules/festival.md](../modules/festival.md) |
| `piper` | Piper | `cli` | 1.8.0 | [docs/modules/piper.md](../modules/piper.md) |
| `gmic` | G'MIC | `cli` | 2.9.4 | [docs/modules/gmic.md](../modules/gmic.md) |
| `asymptote` | Asymptote | `cli` | 3.02 | [docs/modules/asymptote.md](../modules/asymptote.md) |
| `rawtherapee` | RawTherapee | `cli` | 5.11 | [docs/modules/rawtherapee.md](../modules/rawtherapee.md) |
| `darktable` | darktable | `cli` | 5.0.1 | [docs/modules/darktable.md](../modules/darktable.md) |
| `godot` | Godot | `cli` | 4.8 | [docs/modules/godot.md](../modules/godot.md) |
| `kicad` | KiCad | `cli` | 9.0.2 | [docs/modules/kicad.md](../modules/kicad.md) |
| `ngspice` | ngspice | `cli` | 44.2 | [docs/modules/ngspice.md](../modules/ngspice.md) |
| `pymol` | PyMOL | `cli` | 3.1.0 | [docs/modules/pymol.md](../modules/pymol.md) |
| `stellarium` | Stellarium | `cli` | 24.3 | [docs/modules/stellarium.md](../modules/stellarium.md) |
| `prusaslicer` | PrusaSlicer | `cli` | 2.9.2 | [docs/modules/prusaslicer.md](../modules/prusaslicer.md) |
| `reaper` | REAPER (非自由软件，由您安装) | `cli` | 7.86 | [docs/modules/reaper.md](../modules/reaper.md) |
| `solidcraft` | SolidCraft (由您安装) | `cli` | 0.67.0 | [docs/modules/solidcraft.md](../modules/solidcraft.md) |
| `scribus` | Scribus | `cli` | 1.6.3 | [docs/modules/scribus.md](../modules/scribus.md) |
| `latex` | pdfTeX (LaTeX) | `cli` | 3.141592653-2.6-1.40.26 | [docs/modules/latex.md](../modules/latex.md) |
| `drawio` | draw.io | `cli` | 32.8.8 | [docs/modules/drawio.md](../modules/drawio.md) |
| `dia` | Dia | `cli` | 0.98.0 | [docs/modules/dia.md](../modules/dia.md) |
| `jack` | 由 PipeWire 提供的 JACK | `tcp` | PipeWire 1.4.2 | [docs/modules/jack.md](../modules/jack.md) |

各种模式：`tcp`，桥接程序在本地端口上监听（加载到应用中，或者对 `jack` 而言，是声音服务器旁边的独立进程）；`uno`，独立的桥接程序连接到 LibreOffice 所监听的 UNO 端口；`cli`，由一个进程在沙箱中运行每个脚本。

`piper` 引擎的程序不是 Debian 13 的软件包：您需要像对待 GIMP 或 Blender 那样，自己安装 Piper 及其声音，并在 Hub 的配置中声明它们（`libremodular-mcp engines` 会写出可供复制的行）；本项目只提供这个引擎的描述、页面和指南。`reaper` 的程序同样不是：REAPER 不是自由软件，您需要按其许可从发行方处取得，并以同样方式声明。同样，`solidcraft` 运行由您下载的 SolidCraft 发行版的命令行程序。

引擎的文档只用英文写成：它们的读者主要是模型，而把它们维护成多种语言所需的人力，用在引擎上更为合适。这适用于引擎 `python`、`bash`、`lua`、`nodejs`、`ruby`、`povray`、`openscad`、`graphviz`、`lilypond`、`gnuplot`、`pdf`、`hydrogen`、`puredata`、`fluidsynth`、`ffmpeg`、`imagemagick`、`sox`、`lv2`、`csound`、`abc`、`espeak`、`festival`、`piper`、`gmic`、`asymptote`、`rawtherapee`、`darktable`、`godot`、`kicad`、`ngspice`、`pymol`、`stellarium`、`prusaslicer`、`reaper`、`solidcraft`、`scribus`、`latex`、`drawio` 和 `dia` 的指南。`libremodular-mcp engines` 列出二进制程序所带的引擎，说明哪些引擎在这台机器上找到了它们的程序，并给出启用它们的配置行；这个命令不改动任何东西。引擎的列表，包括试用的版本，以及对每个 `cli` 模式的引擎，模型所读的说明，都在 [docs/ENGINES.md](../ENGINES.md) 中，它由引擎的描述生成。

引擎可以串联使用。[一张图、一段文字、一个 PDF，再看一看它的页面](../guides/figure-text-pdf.md)（英文）：`asymptote` 绘图，`bash` 运行 Pandoc，`pdf` 显示每一页，模型因此能看到错误并加以改正。

在 `tcp` 和 `uno` 模式下，Hub 从不应模型的要求启动、关闭或停止应用：桥接程序和应用都在操作员明确的操作下启动，各指南对此有说明，`libremodular-launch libreoffice` 启动 LibreOffice 及其桥接程序，`libremodular-launch jack` 启动声音服务器的桥接程序（其他应用要手动启动）。在 `cli` 模式下，Hub 为每个脚本启动一个引擎进程，对 Inkscape 则运行一次 `inkscape` 来导出截图；它从不触碰操作员打开的 Inkscape 窗口。

## 以进程方式运行的引擎的沙箱

模式为 `cli` 的目标的每个进程，都在由 [bubblewrap](https://github.com/containers/bubblewrap) 构建的沙箱中运行，沙箱内部还有第二道屏障（内核支持时是 Landlock，以及系统调用过滤器）。脚本在其中能看到：

- 它所需要的系统文件，只读；
- 工作目录（`LMM_WORK_DIR`）和交换目录（`LMM_SHARED_DIR`），可读可写；
- 您声明的目录，除此之外没有任何属于您的东西；
- 空的主目录和空的 `/tmp`，都在内存中，脚本结束时消失；
- 没有网络，没有机器的本地套接字，甚至没有 `127.0.0.1` 上的服务器；
- 没有显卡，除非您为接受显卡的引擎（`godot`）写上 `gpu = true`：此时它的脚本能够访问显卡及其内核驱动（见[指南](../modules/godot.md)）；
- 绝不会有令牌、配置和审计日志，即使它们位于您声明的目录之下。

配置中有两个列表，向这些引擎开放您的文件，默认都为空：

```toml
[security]
read_roots = ["/home/alice/pictures"]
extra_write_roots = ["/home/alice/exports"]
```

`read_roots` 是只读的；`extra_write_roots` 可读可写，并且像从前一样，也让桥接程序的脚本能在那里写入。根目录本身和内核的文件系统（`/proc`、`/sys`、`/dev`）即使被声明也绝不挂载。需要按您的情况修改：这些目录是您自己的。请不要以可写方式声明您的主目录：否则脚本可能修改您 shell 的启动文件。

脚本启动的任何东西都不会在这次调用之后存活，也不会比 Hub 活得更久。没有任何设置能让这些引擎在沙箱之外运行：当沙箱无法挂载时（没有 `bubblewrap`、发行版或容器禁止用户命名空间、Hub 由 `root` 启动、对于除 Inkscape 之外的每个这类引擎而言的 Windows），目标以 `unavailable` 作答并附上原因。在 `podman` 或 `docker` 容器中，沙箱要求容器用允许它的选项启动（`podman run --security-opt seccomp=unconfined --security-opt unmask=all` 对 Debian 13 已经足够）。

**Inkscape 有什么变化。** 脚本只读取上面列举的目录：除非您声明它的目录，否则您主目录中的文件是不可见的，您的字体、您的 Inkscape 扩展以及安装在那里的 Python 包也是如此。脚本防护不再适用于它，由沙箱来完成这项工作。在没有这种沙箱的 Windows 上，Inkscape 的行为和从前一样：没有沙箱，脚本防护适用。

## 示例

一个 Calc 脚本，LibreOffice 的桥接程序运行它时，已经定义好了 `doc`（前台的文档，或者 `None`）和 `desktop`，它在没有打开文档时创建文档，写入两个单元格，并返回它写入的内容，下面还有 Hub 的回答。它在没有打开文档的情况下按原样运行过，在 LibreOffice 26.8.3.1（Debian 13 backports 的软件包，不带窗口）中，通过真正的 `libremodular-mcp`。同一个示例也在 [docs/zh-CN/modules/libreoffice.md](modules/libreoffice.md) 中。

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

## 离开这台机器的内容

Hub 返回的一切都会交给语言模型，也就是交给运行它的人。

| 什么 | 是否离开这台机器 |
|---|---|
| 模型写出的脚本 | 是：模型是它的作者 |
| 脚本的 `stdout`、`stderr` 和 `result` | 是：它们可能包含文档的内容 |
| 错误回溯 | 是：它包含这台机器的路径 |
| `state` | 是：它包含取自已打开文档的内容 |
| PDF 表单的值和它页面上的文字（`pdf`） | 是：`state`、脚本和页面图像会把它们带给提供模型的公司 |
| `artifacts` 和 `files` 中的路径、大小和类型 | 是：它们是回答的一部分 |
| 截图的路径 | 是：它是回答的一部分 |
| 声音服务器的端口和连接（`jack` 的 `state`） | 是：它们点出了声卡和开着端口的应用的名称 |
| 截图的图像 | 只有当模型读取该文件时 |
| 审计日志、令牌和配置 | 绝不 |

在已连接的应用中打开机密文档的用户，要知道它的内容可能被模型读到。

Hub 只连接 `127.0.0.1` 上的桥接程序：有一项测试会读取源代码，查找任何其他连接（`cargo test --locked --test invariants`）。

## 局限

- 对于通过桥接程序连接的应用（GIMP、Krita、Blender 和 LibreOffice），以及 Windows 上的 Inkscape，Hub 不是沙箱。脚本以用户的权限运行，在一个其 Python 能做用户所能做的一切的应用中。
- 对这些目标而言，脚本防护能拦住笨拙的脚本，拦不住有意为之的脚本。它在发送之前读取脚本的文本；它看不到 `runpy`、`pickle`、`http.server`、应用的保存功能，也看不到作为参数传给函数的路径。
- 以进程方式运行的引擎的沙箱限制每个进程（内存、处理器时间、打开的文件、进程数量），不限制所有进程合计的内存，也不限制它们在可写目录中填满的磁盘。
- LibreOffice 的 UNO 端口没有任何身份验证：在这台机器上能触及它的任何进程，都可以在没有令牌、没有脚本防护也没有审计日志的情况下驱动 LibreOffice。
- 同一用户的另一个进程可以读取令牌文件；以进程方式运行的引擎的脚本则不能。
- 在 `tcp` 和 `uno` 模式下，一个死循环的脚本会让应用（对 LibreOffice 而言是它的桥接程序）一直忙到它关闭：Hub 对所有客户端回答 `timeout`，然后是 `busy`，并且不会停止它。只有 `cli` 模式会杀死超时的脚本。
- 后台作业不会被保留：MCP 客户端的会话一关闭它就停止，它的回答也随 Hub 一同消失。
- `libremodular-launch` 拒绝组或其他人可写的桥接文件，以及属于您和 root 之外的另一个用户的桥接文件。用 `002` 的 `umask` 做出的克隆，权限为 664：请对桥接文件运行一次 `chmod 600`。权限 600 和 644 被接受；软件包的桥接文件属于 root，权限为 644。

## 测试

以进程方式运行的引擎的测试需要 `bubblewrap` 和无特权的用户命名空间。

```sh
cargo test --locked
python3 -m unittest discover -s tests/bridges
python3 scripts/build_bridges.py --check
```

需要真实应用的测试带有 `#[ignore]` 和它的原因，须有意运行，例如 `cargo test --locked --test libreoffice_real -- --ignored --nocapture`。

完整的检查列表和参与贡献的方式，见 [CONTRIBUTING.md](../../CONTRIBUTING.md)（英文）。

## 署名

LibreModular-MCP 是在一种不对称的人类与 LLM 协作中构建的。角色按实际扮演的情况写下来；完整的列表在 [CONTRIBUTORS.md](../../CONTRIBUTORS.md) 中。

- **Ronan Davalan**：架构师和裁决者。负责发起、确定优先级、提出安全要求、验证和测试。
- **Claude Code（Anthropic）**：系统工程师和主要开发者。负责工作框架、代码、引擎、文档、软件包、网站、翻译和视觉作品的审阅与集成。
- **Claude（Sonnet 5.5，Anthropic）**：*Trois voix, un fichier* 的音乐家和演奏者，该作品用 Hydrogen（鼓）、FluidSynth（贝斯和颤音琴）和 Pure Data（合成与混音）创作并演奏，由 LibreModular-MCP 驱动。
- **Claude Cloud（Anthropic）**：根据指示在分支上编写代码，每次合并之前都经过审阅。
- **Gemini（Google）**：架构顾问和综合者；撰写了奠基笔记，并提出了项目的名称。
- **Muse Spark 1.3（Meta）**：图形设计师；绘制了标志和网站图标。
- **DeepSeek V4.1 Flash 和 MiMo V2.6 Flash（免费模型，通过 opencode）**：Windows 试验的驱动模型，以及首次上手测试中毫无背景知识的访客；它们报告的摩擦点已在这份 README 和各指南中得到修正。

## 安全与许可

请按 [SECURITY.md](../../SECURITY.md) 所说报告漏洞。代码采用 MIT 许可，见 [LICENSE](../../LICENSE)。
