# manny

A terminal UI to see and switch the skills, plugins, subagents and slash commands that
Claude Code, OpenCode and Cursor load, globally and for the current project.

Disabling never deletes anything: the item is moved to a `.disabled/` folder next to its
agent, and enabling moves it back.

## Run

```sh
npx @yoyiyoniu/manny
bunx @yoyiyoniu/manny
npm install -g @yoyiyoniu/manny   # then: manny
```

Linux only (x86_64 and aarch64, static musl binaries). The UI uses a GitHub Dark theme
with its own background, so it needs a terminal with 24-bit color.

```
manny [--project <path>]

  --project <path>  Use <path> as the project root (default: git root of the cwd)
  -h, --help        Print help
  -V, --version     Print version
```

Without `--project`, the project root is the nearest parent folder with `.git`, or the
current folder. When the project root is your home folder, only global items are listed.

The screen has three panels: the agents on the left, the list in the middle and the
detail on the right. **All**, the first agent entry, groups items with the same exact
name, from any agent or shared folder, in one row with the agents that see it and a
location count. The other entries show only that agent's locations. Click or hover a
panel to give it the keyboard, click an agent or a row to select it, drag the borders
between panels to resize them, and use the mouse wheel to scroll. Drag over text inside a panel to select
it: it is copied to the clipboard when you release the button (OSC 52; kitty, foot,
WezTerm, Ghostty, Alacritty and xterm support it).

## Keys

| Key | In the list | In the detail panel |
| --- | --- | --- |
| `↑` `↓` | Move (in the agents panel: change agent) | Move through the agents of the selected item |
| `Tab` `Shift+Tab` | Next / previous tab | Next / previous tab |
| `Enter` | Open the agents panel or expand a plugin | Open the selected location in `$EDITOR` |
| `→` `←` | Move between the agents, list and detail panels | Back to the list |
| `s` | Sort by name, state or scope | |
| `Space` | Open the agents panel (plugins still toggle) | Enable / disable the selected location |
| `a` | | Enable / disable every location of the item |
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

Each tab also shows what that agent reads from other folders, tagged `via .claude`,
`via .agents` or `via .codex`: OpenCode reads `.claude/skills` and `.agents/skills`;
Cursor reads `.agents/skills`, `.claude/skills`, `.codex/skills` and `.claude/agents`.
OpenCode V1 singular folders (`skill/`, `agent/`, `command/`) are not scanned.

## How enabling and disabling works

- **Files and folders** move from `<base>/<path>` to `<base>/.disabled/<path>`, where the
  base is `.claude`, `.config/opencode` (`.opencode` in a project), `.cursor`, `.agents`
  or `.codex`. A plain rename: contents, permissions and symlink text stay as they are.
- **Shared skills.** When a skill is a symlink (for example `~/.claude/skills/x` →
  `~/.agents/skills/x`), the real folder and every symlink pointing to it move together,
  so the skill is turned off in every agent. A real folder outside those bases is not
  moved, only the links.
- **All or nothing.** If any move would overwrite something, nothing moves and the
  status bar shows both paths. If a move fails halfway, the earlier moves are undone.
- **Claude Code plugins** are switched in `enabledPlugins` of the settings file of their
  install scope: `~/.claude/settings.json` (user), `.claude/settings.json` (project) or
  `.claude/settings.local.json` (local). Precedence is local > project > user, so if a
  higher file still enables the plugin the status bar says which one.
- **OpenCode plugins** declared in `opencode.json(c)` are switched by adding or removing
  a `"-<id>"` entry in its `plugins` array.
- Config files are edited in place: only the changed value is touched, comments and
  formatting stay.

## Deleting

`Delete` always asks first, listing every path or config file it will change.

- **Files and folders** go to the system trash (`$XDG_DATA_HOME/Trash`, by default
  `~/.local/share/Trash`), so your file manager can restore them. A shared skill goes
  with its whole group: the real folder and every symlink to it. Its entry in
  `~/.agents/.skill-lock.json` is left as is.
- **Claude Code plugins** are removed from `installed_plugins.json` and from
  `enabledPlugins` of their scope's settings file. The cached `installPath` folder stays.
- **OpenCode plugins** declared in `opencode.json(c)` lose their `<id>` and `-<id>`
  entries.
- Items inside a plugin can only go together with their plugin. If moving one path to
  the trash fails, the ones already moved are put back.

### Things to know

- `npx skills update` may reinstall into `~/.agents/skills` a skill you disabled, because
  its lock file still lists it. Enabling it again then reports a conflict and moves
  nothing; remove one of the two copies by hand.
- Cursor may re-download a plugin from `plugins/cache` that you disabled. Cursor has no
  file-based switch for plugins.

## Development

```sh
cargo test
cargo clippy --all-targets -- -D warnings
cargo run -- --project /path/to/repo
```

### Code layout

- Submodules use `foo.rs` + `foo/`, never `mod.rs`.
- Unit tests go in one file per feature, `foo/tests/<feature>.test.rs`. `foo/tests.rs` is the index: it declares each file with `#[path = "tests/<feature>.test.rs"] mod <feature>;` and holds the module's helpers. Fixtures shared across modules live in `src/fixtures.rs`.
- Items in each file go in this order: `mod`, `use`, `const`, types, `impl`, `pub fn`, private `fn`, `mod tests`.
- Don't add comments. Names should make the code clear on their own.
- `cargo fmt` uses `rustfmt.toml` (140 columns). Lints are in `Cargo.toml` (`[lints]`) and `clippy.toml`.

### Adding an agent

Everything an agent scans is described in `src/agents/<agent>.rs` as an `AgentDef`: its base folders, the folders it reads (`Location::own` for its own base, `Location::shared` for one it shares with other agents) and its plugin scanner.

1. In `src/model.rs`, add the variant to `Agent`, to `Agent::ALL` and to `label`.
2. Create `src/agents/<agent>.rs` with `pub const <AGENT>: AgentDef`.
3. Add it to `REGISTRY` in `src/agents.rs`.

## Release

Releases are built by [cargo-dist](https://github.com/axodotdev/cargo-dist)
(`dist-workspace.toml`, `.github/workflows/release.yml`).

1. Set `version` in `Cargo.toml`, commit and push.
2. Tag and push: `git tag v0.1.0 && git push origin v0.1.0`.
3. CI builds both targets, creates the GitHub Release and publishes
   `@yoyiyoniu/manny` to npm with the `NPM_TOKEN` repository secret.

A tag that does not match the `Cargo.toml` version fails without publishing. To check the
plan locally: `dist plan --tag v0.1.0`.
