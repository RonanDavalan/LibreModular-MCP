# Install LibreModular-MCP with your assistant

You do not need to type a command. Copy the text in the block below, paste it into your assistant (Claude Code, opencode, Cursor or Claude Desktop) and answer when it asks for permission to run something. The assistant downloads the package for your system, checks it, unpacks it in your own folder and declares the server in its own configuration.

What it does not do: use `sudo` or administrator rights, change anything outside the install folder and the configuration of the assistant, or switch on an application you did not name. It works on Linux (x86_64) and Windows (x86_64); for any other system it stops and says so.

What you do afterwards: close the assistant completely and open it again, then ask it to call `get_state` with `target_app` set to `hub`. The answer lists the applications the Hub knows. To make an application such as Blender or LibreOffice answer, start it with its bridge as its guide in [docs/modules/](modules/) says.

```text
Install the MCP server LibreModular-MCP on this computer and declare it in the assistant you are running in. I will not type any command: you run them. Ask me something only where a step says so. Use no sudo and no administrator rights, change nothing outside the install folder and the configuration of this assistant, and switch on no application I did not name. If a step fails, show me the exact error and stop: do not try another way to install.

Releases address: https://api.github.com/repos/RonanDavalan/LibreModular-MCP/releases/latest

1. Find the system and the assistant.
   - System: run `uname -sm` (Linux x86_64) or `ver` (Windows). For any other system, stop and tell me that no package exists for it yet.
   - Assistant: the one you are, among Claude Code, opencode, Cursor and Claude Desktop. If you are none of them, ask me which file declares MCP servers.
2. Download the package for the system.
   - Read the releases address with `curl` (on Windows `curl.exe`). In its JSON, the `assets` list gives file names and `browser_download_url`.
   - Take the asset whose name ends with `-linux-x86_64.mcpb` (Linux) or `-windows-x86_64.mcpb` (Windows), and the asset with the same name followed by `.sha256`.
   - Download both into a new empty folder under the system temporary folder.
3. Check the package. The SHA-256 of the `.mcpb` file (`sha256sum` on Linux, `Get-FileHash` on Windows) must equal the first word of the `.sha256` file. If it differs, stop.
4. Unpack it. A `.mcpb` file is a zip archive.
   - Linux: into `$HOME/.local/share/libremodular-mcp`, with `unzip` (or `python3 -m zipfile -e <file> <folder>` if `unzip` is missing), then `chmod 755` on `server/libremodular-mcp`.
   - Windows: into `%LOCALAPPDATA%\Programs\LibreModular-MCP` (not `%LOCALAPPDATA%\LibreModular-MCP`: the Hub keeps its configuration and its token in `%LOCALAPPDATA%\libremodular-mcp`, the same folder for Windows), with `tar.exe -xf <file> -C <folder>`.
   - The program is `server/libremodular-mcp` (Linux) or `server\libremodular-mcp.exe` (Windows) inside that folder: use its absolute path below.
5. Run `<program> --version` and show me its line. Then run `<program> init` once: it creates the configuration and the token in my user folders.
6. Declare the server under the name `libremodular`: the command is the absolute path of the program and its only argument is `serve`.
   - Claude Code: `claude mcp add libremodular -- <program> serve`.
   - opencode: `opencode mcp add libremodular -- <program> serve`.
   - Cursor: add `"libremodular": {"command": "<program>", "args": ["serve"]}` under `mcpServers` in `.cursor/mcp.json` of my home folder.
   - Claude Desktop: the same entry under `mcpServers` in `claude_desktop_config.json` (Windows: `%APPDATA%\Claude`).
   - For a JSON file: copy it to a `.bak` file first, keep every other entry, create the file with only this entry if it does not exist.
7. Run `<program> engines` and check that it lists engines. Do not run `serve` yourself: the assistant starts it.
8. End with at most six lines: the system, the version, the install folder, the command or file you used to declare the server, and this instruction for me: "Close the assistant completely, open it again, then ask it to call get_state with target_app hub."
```

The same Hub also builds from the sources and installs from a Debian package: see the [README](../README.md).
