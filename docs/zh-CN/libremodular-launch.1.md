---
title: LIBREMODULAR-LAUNCH
section: 1
header: LibreModular-MCP
---

# 名称

libremodular-launch - 启动 LibreOffice 或声音服务器的 LibreModular-MCP 桥接程序

# 概要

**libremodular-launch libreoffice --bridge-file** *path*

**libremodular-launch libreoffice --stop**

**libremodular-launch jack --bridge-file** *path*

**libremodular-launch jack --stop**

**libremodular-launch** {**-h**|**--help**}

# 描述

**libremodular-launch libreoffice** 启动在 127.0.0.1 上监听 UNO 的 LibreOffice，然后启动把它连接到 Hub 的桥接程序，随后返回。命令返回之后，这两个进程继续运行。两者的参数列表都由程序固定；令牌以其文件路径的形式交给桥接程序，绝不作为一个值传递。

端口来自配置中已启用的 **libreoffice-writer**、**libreoffice-calc** 和 **libreoffice-impress** 目标（**uno_port** 和 **bridge_port**）。一个 LibreOffice 和一个桥接程序为它们全部服务，所以已启用的目标必须使用相同的端口。

当同一用户的 LibreOffice 已在运行时，命令拒绝启动：它从不附着到可能存有未保存工作的实例上，也从不关闭不是它启动的实例。当较早一次启动的桥接程序仍在运行时，它同样拒绝启动第二个桥接程序。

**libremodular-launch jack** 启动把声音服务器（由 PipeWire 提供的 JACK）连接到 Hub 的桥接程序，随后返回。它不启动其他任何东西：声音服务器归操作员所有，命令从不启动、停止或更改它。端口来自配置中已启用的 **jack** 目标（**port**）。桥接程序通过 **XDG_RUNTIME_DIR**、**PIPEWIRE_RUNTIME_DIR** 和 **PIPEWIRE_REMOTE** 找到声音服务器，只要命令有这些变量，就会把它们交给桥接程序。正在运行的 LibreOffice 不构成障碍；较早一次 jack 启动的桥接程序仍在运行则构成障碍。

其他应用没有启动器：请按它们的指南所说，手动启动它们的桥接程序。**libremodular-launch gimp**、**krita**、**blender** 和 **inkscape** 以这条提示作答，并以 2 退出。

# 选项

**--bridge-file** *path*
:   *uno_bridge.py* 的绝对路径（对 **jack** 则是 *jack_bridge.py*）。该文件必须是普通文件，不能是链接，属主为当前用户或 root，且组和其他人不可写。

    使用已安装的软件包时：

    */usr/share/libremodular-mcp/bridges/uno_bridge.py*\
    */usr/share/libremodular-mcp/bridges/jack_bridge.py*

    在源码的克隆中，它是 *bridges/generated/* 中的文件 *uno_bridge.py* 或 *jack_bridge.py*，权限为 664 时必须先修改，例如用 **chmod 600**。

**--stop**
:   在检查记录下来的进程仍然是那个桥接程序之后，结束较早一次启动的桥接程序。LibreOffice 保持运行：关闭它由您自己决定。对 **jack** 而言，声音服务器不受影响。

**-h**, **--help**
:   打印用法并退出。

# 文件

*$XDG_RUNTIME_DIR/libremodular-mcp/launch/libreoffice.pids*
:   最近一次启动的进程，权限 600。

*$XDG_RUNTIME_DIR/libremodular-mcp/launch/jack.pids*
:   最近一次 **jack** 启动的桥接程序，权限 600。

*$XDG_CONFIG_HOME/libremodular-mcp/config.toml*
:   由 **libremodular-mcp init**(1) 创建。

*$XDG_CONFIG_HOME/libremodular-mcp/token*
:   由 **libremodular-mcp init**(1) 创建。

# 退出状态

**0**
:   完成。

**1**
:   失败：配置无法读取、没有 **XDG_RUNTIME_DIR**、有程序没有启动。

**2**
:   用法有误，或者是您可以排除的拒绝：没有已启用的 LibreOffice 目标或 jack 目标、端口不一致或相同、桥接文件不可信、LibreOffice 或桥接程序已在运行。

# 示例

用已安装的软件包启动 LibreOffice 及其桥接程序，然后停止桥接程序：

```sh
libremodular-launch libreoffice --bridge-file /usr/share/libremodular-mcp/bridges/uno_bridge.py
libremodular-launch libreoffice --stop
```

启动声音服务器的桥接程序，然后停止它：

```sh
libremodular-launch jack --bridge-file /usr/share/libremodular-mcp/bridges/jack_bridge.py
libremodular-launch jack --stop
```

# 另请参阅

**libremodular-mcp**(1)
