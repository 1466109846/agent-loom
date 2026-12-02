# Loom MCP setup

`loom.exe` is both the CLI and the MCP server. The ZIP does not need a second MCP executable, URL, port or API key. First extract the package and confirm `loom.exe --help` works.

## Generic stdio entry

- Transport: `stdio`
- Command: the absolute path to `loom.exe`
- Arguments: `serve`
- Start the client in the intended project directory.

Loom walks upward from the server process working directory to the nearest bound project. If a client starts its child outside the project, set that project-level entry's arguments to `--root`, the project's absolute path, `serve`. Do not put one project's root in a user-wide entry.

## ZCode

Merge only the `loom` entry into the existing user file `~/.zcode/cli/config.json` under `mcp.servers`:

```json
{
  "mcp": {
    "servers": {
      "loom": {
        "type": "stdio",
        "command": "C:/Tools/Loom/loom.exe",
        "args": ["serve"],
        "enabled": true
      }
    }
  }
}
```

Reconnect under Settings → MCP or open a new session. A workspace-level service may require explicit trust; verify the executable path and arguments before trusting it.

## Claude Code

```sh
claude mcp add --scope user --transport stdio loom -- "C:/Tools/Loom/loom.exe" serve
claude mcp get loom
```

Remove it with `claude mcp remove --scope user loom` (use the original scope if registered differently).

## OpenAI Codex

```sh
codex mcp add loom -- "C:/Tools/Loom/loom.exe" serve
codex mcp get loom --json
```

Or merge into the active `config.toml` (`$CODEX_HOME/config.toml` when `CODEX_HOME` is set):

```toml
[mcp_servers.loom]
command = "C:/Tools/Loom/loom.exe"
args = ["serve"]
```

## Verify

Call `resume` and check both project ID and root. A bound project lists the available Loom tools; an unbound project lists only `resume` and will not create a database automatically. Follow `loom guide` and explicitly run `init` and `index`, then reconnect if the client did not refresh its tool list.

The MCP service is built into the same executable as the CLI. Do not enter secrets in the MCP command or share them in chat.
