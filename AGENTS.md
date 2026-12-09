`manny` es una TUI en Rust (ratatui + crossterm) que lista, activa, desactiva y borra las skills, plugins, subagentes y comandos de Claude Code, OpenCode y Cursor, tanto globales (`~`) como del proyecto. Funciona en Linux, macOS y Windows. El comportamiento de cara al usuario está documentado en el `README.md`.

## Comandos

```sh
cargo build
cargo run -- --project /ruta/al/repo        # necesita una terminal interactiva
cargo test                                  # todos los tests
cargo test ui::tests::search                # los tests de una feature
cargo test search_filters_every_tab         # un solo test, por nombre
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

Antes de dar por terminado un cambio tienen que pasar `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` y `cargo test`.

## Arquitectura

El flujo es `main` → `ui` → `scan` → `agents` → `toggle`/`config`/`trash`.

- `main.rs`: lee los argumentos y decide la raíz del proyecto, que es el ancestro más cercano con `.git`. Si la raíz es `~`, no hay proyecto. Canonicaliza `home` y el proyecto, porque la fusión de filas compara rutas reales.
- `model.rs`: tipos compartidos. Cada `Item` es una fila de la lista, con un `id` que no cambia entre reescaneos. Su campo `Toggle` indica cómo se activa o desactiva:
  - `Files`: mueve archivos.
  - `ClaudePlugin`: edita `enabledPlugins`.
  - `ConfigPlugin`: edita el array `plugins` de un `opencode.json(c)` o de cualquier config definida en el JSON de agentes.
  - `None`: no se puede alternar.
- `agents.rs` + `agents/<agente>.rs`: aquí está todo lo que es propio de cada agente. `agents/registry.rs` mantiene el `Registry` en tiempo de ejecución: `builtin.json` trae las definiciones por defecto (Claude Code, OpenCode y Cursor), `parse.rs` lee el JSONC del usuario, `merge.rs` las combina por `id` (global > built-in, proyecto > global) y `paths.rs` decide la ruta del archivo en cada SO (`agents.jsonc` o `agents.json`). `main` carga el registry con `agents::load` (que crea el `agents.jsonc` global a partir de `starter.jsonc` si no hay ninguna config) y lo pasa a `ui::run`; `App` lo guarda y lo pasa explícito a `scan`, `toggle::apply/delete/bases` y al render. No hay estado global: los tests usan `builtin()` (re-exportado en `fixtures`) o uno propio con `from_defs`/`load_from`.

  Cada `AgentDef` tiene sus bases (global y de proyecto), sus `Location`s (`sub`, `via`, `recursive`), un `PluginSpec` (`claude`, `opencode` o `cursor` para los scanners propios, o `folder`/`array` para los agentes definidos por JSON en `agents/generic.rs`), su `color` y sus rutas `detect`. `load` descarta los agentes no instalados: un agente existe si su base global está en el home, su base de proyecto está en el proyecto o alguna ruta `detect` aparece en cualquiera de los dos.

  El registry determina el orden de escaneo y de las pestañas. `base_dirs` saca de él las bases y carpetas `via` donde se puede crear `.disabled/`.
- `scan.rs`: recorre el registry sin conocer ningún agente en concreto. Para cada ubicación lee la carpeta activa y su copia en `.disabled/`. Después:
  1. `scan/merge.rs` junta en una fila los items del mismo agente que apuntan a la misma ruta real.
  2. `link_groups` forma grupos de symlinks que se mueven juntos entre todos los agentes.
  3. Añade los plugins de cada agente y las fuentes de `~/.agents/.skill-lock.json`.

  `scan/files.rs` se encarga de leer el disco y el frontmatter YAML.
- `toggle.rs`: desactivar significa "aparcar": `<base>/<ruta>` se mueve a `<base>/.disabled/<ruta>` (`park`/`unpark`). Los movimientos son de todo o nada: antes de mover se comprueba que no haya conflictos, y si un `rename` falla se deshace lo que ya se movió. Borrar manda a la papelera del sistema (`trash.rs`: freedesktop en Unix, `~/.Trash` en macOS, Papelera de reciclaje en Windows) con la misma garantía de deshacer donde la plataforma lo permite.
- `config.rs`: edita JSON/JSONC en el sitio con el CST de `jsonc-parser`. Así solo cambia el valor tocado y se conservan los comentarios y el formato. Si el archivo no es JSON válido, no se escribe nada.
- `ui.rs` + `ui/`: contiene el estado `App`, el bucle de eventos y la apertura de `$EDITOR`. Se reparte así:
  - `input.rs`: teclas.
  - `render.rs`: dibujo.
  - `theme.rs`: paleta GitHub Dark.
  - `text.rs`: ajuste de texto.

  Solo `ui::run` lee el entorno (`XDG_DATA_HOME`, `EDITOR`) y `agents::load` carga la configuración de agentes desde `main`, para que los tests nunca toquen la papelera ni el home reales.

### Añadir un agente

1. Para un agente popular con definición permanente, añade una entrada a `src/agents/registry/builtin.json` (id, etiqueta, color, bases y locations). No hace falta tocar código Rust. Para uno propio del usuario, basta con el JSON de configuración; no hace falta recompilar.
2. Si necesita un scanner de plugins nuevo, amplía `PluginSpec` y `agents/generic.rs` (o `agents/<agente>.rs` si es un formato cerrado propio).
3. Añade sus tests en `src/agents/registry/tests/` (parse, merge), `src/agents/tests/generic.test.rs` (plugins) y actualiza `every_location_row_is_scanned…` (`scan/tests/locations.test.rs`) si lee carpetas compartidas nuevas.

`Agent(n)` es la posición del agente en el registry: la asigna `merge::number` al fusionar y otra vez al filtrar los no instalados. La etiqueta y el color se piden al registry (`registry.label(a)`, `registry.color(a)`); en los tests, `fixtures::agent("claude")` resuelve un id del registry por defecto.

## Reglas

- **Sin comentarios nuevos**: ni `//`, ni `///`, ni `//!`, ni en los `.toml`. Los nombres de módulos, funciones y tipos tienen que bastar para entender el código. Los comentarios que ya existen se respetan.
- **Módulos**: se usa `foo.rs` + `foo/`, nunca `mod.rs`.
- **Orden dentro de cada archivo**: `mod` → `use` (std, externas y luego `super`/`crate`, separados por una línea en blanco) → `const` → tipos → `impl` → `pub fn` → `fn` privadas → `#[cfg(test)] mod tests;` al final.
- **Tests**:
  - Van en un archivo por feature, `src/<mod>/tests/<feature>.test.rs`, que empieza con `use super::*;`.
  - `src/<mod>/tests.rs` hace de índice: declara cada archivo con `#[path = "tests/<feature>.test.rs"] mod <feature>;`, porque Rust no admite puntos en el nombre de un módulo, y contiene los helpers propios de ese módulo.
  - Los fixtures que usan varios módulos (`Fx`, `fx`, `write`, `skill`, `symlink`, `find`) están en `src/fixtures.rs`.
  - Los tests de `main` se cargan con `#[path = "main/tests.rs"]`, porque es la raíz del crate.
  - Los tests trabajan en un `tempdir` (`fx()`) y nunca tocan `~` ni la papelera real.
- **Errores**: las funciones devuelven `Result<_, String>` con la ruta en el mensaje. Fuera de los tests no se usa `unwrap()`: clippy lo marca con `unwrap_used`, y `clippy.toml` lo permite dentro de los tests.
- **Formato**: `rustfmt.toml` fija 140 columnas y `use_small_heuristics = "Max"`. `group_imports` solo existe en nightly, así que los grupos de imports se mantienen a mano.
- Los mensajes de commit siguen Conventional Commits y se escriben en español.

## Cambios planificados (OpenSpec)

Las propuestas, specs y tareas viven en `openspec/changes/<cambio>/`. Para trabajar con ellas hay skills y comandos en `.claude/` y `.opencode/` (`opsx:propose`, `opsx:apply`, `opsx:archive`…). Antes de implementar una feature que tenga un cambio abierto, lee su `proposal.md`, `specs/` y `tasks.md`.

## Release

La release se publica con cargo-dist (`dist-workspace.toml`, `.github/workflows/release.yml`), que genera binarios para Linux (musl x86_64 y aarch64), macOS (x86_64 y aarch64) y Windows (x86_64) y los publica en npm como `@yoyiyoniu/manny`.

Cada push a `main` publica una versión: `.github/workflows/auto-release.yml` sube el patch de `Cargo.toml` si su versión ya tiene tag, hace commit en `main` y lanza `release.yml` por `workflow_dispatch` (`dispatch-releases = true`), que crea la GitHub Release con su tag y publica en npm. Para sacar una minor o una major, sube tú la `version` en `Cargo.toml` y esa se publica tal cual.

`release.yml` lo genera cargo-dist: no se edita a mano, se regenera con `dist generate` (versión `cargo-dist-version` de `dist-workspace.toml`). Para comprobar una release en local: `dist plan --tag vX.Y.Z`.
