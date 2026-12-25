---
title: LIBREMODULAR-MCP
section: 1
header: LibreModular-MCP
---

# 名称

libremodular-mcp - 让语言模型通过在桌面应用中运行脚本来驱动它们的 MCP 服务器

# 概要

**libremodular-mcp** [**serve**]

**libremodular-mcp init** [**--rotate**]

**libremodular-mcp engines**

**libremodular-mcp apps** {**list**|**enable** _名称_|**disable** _名称_}

**libremodular-mcp** {**-h**|**--help**|**-V**|**--version**}

# 描述

**libremodular-mcp** 就是 Hub：一个在标准输入和标准输出上使用模型上下文协议（Model Context Protocol）的二进制程序，向模型提供两个工具，**execute_script** 和 **get_state**。Hub 把脚本发送给 *target_app* 所指应用的桥接程序，或者把它作为同名引擎的一个进程来运行，然后返回脚本打印的内容、它的结果，或者应用自己的错误回溯。桥接程序是一个 Python 文件，在应用内部或应用旁边运行；Hub 不会启动其中任何一个，只有 LibreOffice 的桥接程序例外，它由 **libremodular-launch**(1) 应请求启动。

引擎（模式为 **cli** 的目标：**inkscape**、**python**、**bash**、**lua**、**nodejs**、**ruby**、**povray**、**openscad**、**graphviz**、**lilypond**、**gnuplot**、**pdf**、**hydrogen**、**puredata**、**fluidsynth**、**ffmpeg**、**imagemagick**、**sox**、**lv2**、**csound**、**abc**、**espeak**、**festival**、**piper**、**gmic**、**asymptote**、**rawtherapee**、**darktable**、**godot**、**kicad**、**ngspice**、**pymol**、**stellarium**、**prusaslicer**、**reaper**、**solidcraft**、**scribus**、**latex**、**drawio** 和 **dia**）的每个进程，都在由 **bwrap**(1) 0.8 或更高版本构建的沙箱中运行：它能看到所需的系统文件、它的工作目录和交换目录，以及配置中 **read_roots**（读取）和 **extra_write_roots**（读取和写入）的目录；它没有网络，主目录是空的；令牌、配置和审计日志从不向它显示。当沙箱无法建立时，该目标回答 **unavailable** 并给出原因。在没有这种沙箱的 Windows 上，**inkscape** 不使用沙箱运行，其他引擎不可用。

模式为 **cli** 的目标，如果其脚本可能运行得比 **default_timeout_s** 更久，则在发送时把 **background** 设为 true：**execute_script** 立即以状态 **running** 和一个 **job** 作答，而以目标 **job:**_id_ 调用 **get_state** 会返回同一个对象，先是仍在运行，然后是最终结果。作业与其他任何调用一样要通过检查，最多运行 **background_timeout_s**，随 Hub 一同结束，并在启动和结束时各向审计日志写入一行，两行都带有 **job** 键。最近 32 个已结束作业的回答保存在内存中。通过桥接程序连接的应用一次只运行一个脚本，并拒绝作业。

MCP 客户端用参数 **serve** 启动 Hub。在您用 **apps enable** 要求启用某个应用，或于配置文件中为它设置 **enabled = true** 之前，没有任何应用被启用；未启用的目标不会列给模型，发给它的脚本会被拒绝。

# 命令

**serve**
:   在标准输入和输出上提供 MCP 服务。没有给出命令时，这是默认行为。令牌不存在时，首次启动会像 **init** 一样创建令牌和示例配置，且不显示令牌，并在错误输出上说明没有任何目标被启用以及如何启用一个。当令牌的权限过宽，或者没有设置 **XDG_RUNTIME_DIR** 时，Hub 拒绝启动。

**init**
:   创建配置目录、一份所有应用都被禁用的示例配置，以及桥接程序校验的令牌。只需运行一次。它从不覆盖配置，并保留已有的令牌。

**engines**
:   列出二进制程序所带的引擎，说明哪些引擎在这台机器上找到了它们的程序，并打印启用它们的配置行。它既不读取配置也不读取令牌，什么也不改动。

**apps**
:   选择模型可以接触什么。**apps list** 为每个目标说明它是已启用还是已停用，并标出程序找不到的已启用目标。**apps enable** _名称_ 和 **apps disable** _名称_ 替换配置文件中该目标的小节里的 **enabled** 行，保留其他所有行、注释和顺序，以模式 600 重新写入文件，并在名称不是目标时拒绝，同时给出有效的名称。已经在运行的 Hub 保持它先前的选择：请重启 MCP 客户端。发送给经桥接程序连接的应用的脚本以您的权限运行，可以改写配置文件；这个改动会影响下一个启动的 Hub。

# 选项

**--rotate**
:   与 **init** 一起使用：替换已有的令牌。每个正在运行的桥接程序仍持有旧令牌，必须重新启动。

**-h**, **--help**
:   打印帮助并退出。

**-V**, **--version**
:   打印 *libremodular-mcp* 及其后的版本，然后退出。

# 文件

*$XDG_CONFIG_HOME/libremodular-mcp/config.toml*
:   配置文件，权限 600。默认位置是 *~/.config/libremodular-mcp/config.toml*。它的 **[hub]** 一节限定大小和时间：**default_timeout_s**（30）是一次调用等待其脚本的时间，最多为 **max_timeout_s**（300）；**max_background_jobs**（4，范围 0 到 64）是可以同时运行的后台作业数量，0 表示全部拒绝；**background_timeout_s**（3600，不小于 **default_timeout_s**）是一个作业可以运行的时间，引擎的描述可以缩短它；**max_script_bytes**（262144）是接受的最大脚本；**max_output_bytes**（1048576）限定脚本打印和返回的内容以及一个状态的大小，有内容被截断时，回答会注明 **truncated**。它的 **[security]** 一节包含 **read_roots**，即沙箱中的引擎可以读取的绝对目录，默认为空，以及 **extra_write_roots**，即它们可以写入的目录。

*$XDG_CONFIG_HOME/libremodular-mcp/token*
:   桥接程序的令牌，权限 600。它从不被打印。

*$XDG_STATE_HOME/libremodular-mcp/audit.jsonl*
:   审计日志，每次工具调用一行，权限 600。默认位置是 *~/.local/state/libremodular-mcp/audit.jsonl*。当日志已没有空间写入某一次调用的那一行时，例如磁盘已满，这次调用会被拒绝。

*$XDG_RUNTIME_DIR/libremodular-mcp/*
:   易失文件，权限 700：工作目录、交换目录和截图。单个 Hub 使用这个目录；同时运行的每个其他 Hub 使用 *workspaces/* 加上它的工作区名称。超过 20 MiB 的截图会被拒绝，最多保留 50 张，且不保留超过一小时的。

*/usr/share/libremodular-mcp/bridges/*
:   软件包安装的桥接程序，属主为 root，所有人可读：*gimp_bridge.py*、*krita_bridge.py*、*blender_bridge.py*、*uno_bridge.py* 和 *jack_bridge.py*。
    每个应用的指南说明了如何启动它的桥接程序，这些指南位于 */usr/share/doc/libremodular-mcp/docs/modules/* 。
    桥接程序会一直运行启动时所用的代码：更新之后请重新启动它。

*/usr/share/doc/libremodular-mcp/*
:   README 和各指南，包括 *docs/GUIDE_LLM.md*，模型在使用这些工具之前要先阅读它。

# 环境

**XDG_RUNTIME_DIR**
:   **serve** 需要它。桌面会话会设置它。

**LIBREMODULAR_WORKSPACE**
:   这个 Hub 的工作区，由 1 到 32 个字母、数字、*-* 或 *_* 组成。没有它时，**serve** 取第一个空闲的工作区。当另一个正在运行的 Hub 占有该工作区时，它拒绝启动。

**XDG_CONFIG_HOME**, **XDG_STATE_HOME**
:   配置和日志的基础目录。没有设置它们时，由 **HOME** 给出 *~/.config* 和 *~/.local/state*。

# 退出状态

**0**
:   成功。

**1**
:   失败：没有可用的基础目录、令牌缺失或不安全、有文件无法写入。

**2**
:   命令行有误。

# 示例

创建配置和令牌：

```sh
libremodular-mcp init
```

在 MCP 客户端中声明 Hub：命令是 */usr/bin/libremodular-mcp*，参数为 **serve**。

# 可用性

0.3.0 版本为 Debian 和 Ubuntu、Fedora、openSUSE Leap 以及 Arch Linux 打了包；它的安装、使用、从 0.2.1 升级和卸载，已在 README 列出的每个版本的虚拟机上验证过；Debian 13 则在两台物理机器上验证过。请安装您所属系列的软件包：

```sh
sudo apt install ./libremodular-mcp_*_amd64.deb
sudo dnf install ./libremodular-mcp-*.fc*.x86_64.rpm
sudo zypper install --allow-unsigned-rpm ./libremodular-mcp-*.leap*.x86_64.rpm
sudo pacman -U ./libremodular-mcp-*-x86_64.pkg.tar.zst
```

# 另请参阅

**libremodular-launch**(1), **bwrap**(1)
