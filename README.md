![manny listing 240 skills across Claude Code, OpenCode and Cursor, with the detail of agent-browser](https://raw.githubusercontent.com/Yoyiyoniu/manny/main/assets/shot.png)

<h1 align="center">Manny</h1>

<p align="center">
  See and switch every skill, plugin, subagent and slash command that Claude Code,
  OpenCode and Cursor load, from one terminal screen.
</p>

- One list for the three agents, globally (`~`) and for the current project.
- Shows which agents load each item, through which folder, and whether it is on or off.
- Disabling never deletes anything: the item moves to a `.disabled/` folder next to its
  agent, and enabling moves it back.
- Symlinked skills shared between agents move together, all or nothing.
- Config files (`settings.json`, `opencode.json(c)`) are edited in place, keeping
  comments and formatting.

## Install

```sh
npm install -g @yoyiyoniu/manny
manny
```

Or run it once without installing:

```sh
npx @yoyiyoniu/manny
bunx @yoyiyoniu/manny
```

Requirements: Linux (x86_64 or aarch64), macOS (Intel or Apple Silicon) or Windows
(x86_64), and a terminal with 24-bit color, since the UI draws its own GitHub Dark
background. Icons need a [Nerd Font](https://www.nerdfonts.com/) (v3); without one they
show as empty boxes. On Windows, running the tests needs Developer Mode (or an admin shell) for
the symlink fixtures.

## Usage

```
manny [--project <path>]

  --project <path>  Use <path> as the project root (default: git root of the cwd)
  -h, --help        Print help
  -V, --version     Print version
```

Without `--project`, the project root is the nearest parent folder with `.git`, or the
current folder. When the project root is your home folder, only global items are listed.

The screen has three panels: the agents on the left, the list in the middle and the
detail on the right. Above the list, a 2×2 grid of tiles (Skills, Plugins, Agents,
Commands) picks which type the list shows, each with its count; while searching, it jumps
to a type with results if the current one has none. **All**, the first agent entry, groups items with the same exact
name, from any agent or shared folder, in one row with the agents that see it and a
location count. The other entries show only that agent's locations. Click or hover a
panel to give it the keyboard, click an agent, a tile or a row to select it, drag the borders
between panels to resize them, and use the mouse wheel to scroll. Drag over text inside a panel to select
it: it is copied to the clipboard when you release the button (OSC 52; kitty, foot,
WezTerm, Ghostty, Alacritty and xterm support it).

## Keys

| Key | In the list | In the detail panel |
| --- | --- | --- |
| `↑` `↓` | Move; `↑` on the first row goes to the type grid (in the agents panel: change agent) | Move through the agents of the selected item |
| `Tab` `Shift+Tab` | Next / previous tab | Next / previous tab |
| `Enter` | Open the detail panel or expand a plugin; in the type grid, go to the list | |
| `→` `←` | Move between the agents, type grid, list and detail panels; in the grid, arrows move between tiles | Back to the list |
| `s` | Sort by name, state or scope | |
| `t` | Enable / disable the selected item | Enable / disable the selected location |
| `c` | Copy the selected item's path | Copy the selected location's path |
| `a` | | Enable / disable every location of the item |
| `r` | Show the file raw, with line numbers, or rendered as Markdown | Same |
| `Delete` | Delete, after confirming | Delete the selected location, after confirming |
| `Ctrl+F` | Focus the search bar; searches all tabs (`Enter` keeps the filter, `Esc` clears it) | |
| `Ctrl+V` or paste | Pastes into the search bar, as one line (`Ctrl+V` reads the clipboard with `wl-paste`, `xclip` or `xsel`) | |
| `F5` | Rescan | Rescan |
| `q` `Ctrl+C` | Quit | Quit |

Every enable or disable asks for confirmation first, lists every path or config file that
will change and, when a shared path moves, the agents affected by it. In the detail panel
the locations are ordered with the enabled ones first.

## What it scans

`~` is the global scope (`[G]`), the project root is the project scope (`[P]`).

| Agent | Skills | Subagents | Commands | Plugins |
| --- | --- | --- | --- | --- |
| Claude Code | `.claude/skills/<n>/SKILL.md` | `.claude/agents/*.md` | `.claude/commands/**/*.md` | `~/.claude/plugins/installed_plugins.json` |
| OpenCode | `~/.config/opencode/skills`, `.opencode/skills` | `agents/*.md` | `commands/*.md` | `plugins/*` and the `plugins` array of `opencode.json(c)` |
| Cursor | `.cursor/skills` | `.cursor/agents/*.md` | `.cursor/commands/*.md` | `.cursor/plugins/local/*`, `.cursor/plugins/cache/<marketplace>/*` |
| Gemini CLI | `.gemini/skills` | - | - | - |
| GitHub Copilot CLI | `.copilot/skills`, `.github/skills` | - | - | - |
| Windsurf | `.codeium/windsurf/skills`, `.windsurf/skills` | - | - | - |
| Cline | `.cline/skills` | - | - | - |
| Roo Code | `.roo/skills` | - | - | - |
| Kiro | `.kiro/skills` | - | - | - |

Each tab also shows what that agent reads from other folders, tagged `via .claude`,
`via .agents`, `via .codex`, `via .clinerules` or `via .github`: OpenCode reads
`.claude/skills` and `.agents/skills`; Cursor reads `.agents/skills`, `.claude/skills`,
`.codex/skills` and `.claude/agents`; Copilot CLI and Cline also read `.claude/skills`.
OpenCode V1 singular folders (`skill/`, `agent/`, `command/`) are not scanned.

## Configuration

Agent compatibility is data driven. Claude Code, OpenCode and Cursor are built into the
binary; every other agent lives in a JSONC file you can edit (comments and trailing commas
are allowed; `agents.jsonc` wins when both names exist):

- Linux: `$XDG_CONFIG_HOME/manny/agents.jsonc` (or `~/.config/manny/agents.jsonc`)
- macOS: `~/Library/Application Support/manny/agents.jsonc`
- Windows: `%APPDATA%\manny\agents.jsonc`
- Project override: `<project>/.manny/agents.jsonc`

On first run, when the global folder has no `agents.jsonc` or `agents.json`, manny creates
`agents.jsonc` there with Gemini CLI, GitHub Copilot CLI, Windsurf, Cline, Roo Code and
Kiro. manny never overwrites it. If you delete it, it comes back on the next run: to drop
those agents, leave `{ "agents": [] }` instead.

`agents.json` works too, in the same folders. Definitions are merged by `id`: the global file overrides built-ins, and the project
file overrides the global one. Only agents that are actually installed are shown: an
agent appears when its `globalBase` exists in your home, its `projectBase` exists in the
project, or any path listed in `detect` exists in either place. `"disabled": true`
removes an agent (only the `id` is needed). An invalid file is ignored with a warning in
the UI; startup still works. The configuration is read at startup, so restart manny
after editing it (`F5` only rescans folders).

```jsonc
// ~/.config/manny/agents.jsonc
{
  "agents": [
    {
      "id": "gemini",
      "label": "Gemini CLI",
      "color": "#4285f4",
      "globalBase": ".gemini",
      "projectBase": ".gemini",
      "locations": [
        { "kind": "skill", "sub": "skills" },
        { "kind": "skill", "sub": "skills", "via": ".agents" }
      ],
      "plugins": { "kind": "folder", "sub": "plugins", "layout": "flat" }
    }
  ]
}
```

Every field except `id`, `globalBase` and `projectBase` is optional: `label` defaults
to the id, `color` (hex, used for the tab, the group marker and the detail) defaults to
white, `icon` (one Nerd Font glyph shown before the label in the detail panel) defaults
to a robot (`󰚩`), and `detect` defaults to the two bases. Use `detect` to point at the real
installation marker when the agent stores its config elsewhere, for example
`"detect": [".config/myagent", ".myagent"]`.

`kind` is `skill`, `agent`, `command` or `plugin`; `recursive: true` includes nested
folders (commands do this by default for Claude Code). `via` adds a shared folder that
the agent reads. `plugins` accepts `"claude"`, `"opencode"`, `"cursor"`, a `folder`
spec (`layout` can be `flat` or `cache`) or an `array` spec:

```jsonc
"plugins": { "kind": "array", "file": "config.json", "key": "plugins" }
```

An `array` plugin is enabled by its id in the array and disabled by `-<id>`; manny adds
and removes those entries in place, preserving the rest of the file. A `folder` plugin
is enabled or disabled by moving its folder to `.disabled/`, like any other item.
