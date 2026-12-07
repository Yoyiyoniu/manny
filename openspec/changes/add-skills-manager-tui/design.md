# Design

## Context

Es un repo vacío: solo tiene `openspec/` y sin commits. El motivo está en `proposal.md`. Los requisitos están en `specs/item-discovery`, `specs/item-toggle`, `specs/tui` y `specs/npm-distribution`.

Hechos observados en la máquina del usuario que condicionan el diseño:

- 137 de las entradas de `~/.claude/skills` y `~/.cursor/skills` son **symlinks relativos** (`../../.agents/skills/<n>`) a `~/.agents/skills`. Esas skills las maneja `npx skills` con `~/.agents/.skill-lock.json`.
- Los plugins de Claude Code se leen de `~/.claude/plugins/installed_plugins.json` (`version: 2`, con entradas `scope` `user` o `local` + `projectPath` e `installPath`). Su estado está en `enabledPlugins`, y una clave ausente cuenta como **apagado** según la doc oficial. Precedencia: `local > project > user`.
- Los plugins de Cursor se guardan en `~/.cursor/plugins/cache/<marketplace>/<plugin>/<sha>/` y `~/.cursor/plugins/local/<id>/`. Cursor no tiene un toggle en archivo.
- OpenCode 2.4.3 trabaja con config V2: carpetas en plural y arreglo `plugins` con prefijo `-`. El usuario todavía tiene carpetas V1 en singular, que por decisión suya **no** se escanean.
- Toolchain: rustc/cargo 1.95 (edición 2024 por defecto), node 26, bun 1.4. `cargo-dist` no está instalado.
- Versiones verificadas: `ratatui` 0.30.2 re-exporta `crossterm` 0.29, y `cargo add crossterm` resuelve 0.29.0, así que no hay duplicado. `jsonc-parser` 0.34 trae la feature `cst` para editar conservando el formato.

## Goals / Non-Goals

**Goals:**
- Que la lógica de descubrimiento y de alternar sea testeable sin tocar el `$HOME` real: toda función recibe `home` y `project` como parámetros.
- Que una operación nunca deje un estado a medias: se prevalidan los conflictos antes de mover y se hace rollback si algo falla.
- Pocas dependencias: `ratatui`, `crossterm`, `jsonc-parser` y `yaml-rust2`. Para tests, `tempfile`.

**Non-Goals:**
- No observar el disco en vivo (se refresca con F5 y después de cada cambio).
- No leer managed settings de Claude Code ni la carpeta `.grok/` de Cursor.
- No hacer CI de tests en PRs (no se pidió). El único workflow es el de release.
- No soportar plataformas fuera de Linux musl.

## Decisions

### 1. Estructura del crate (un solo binario, seis módulos)

```
src/main.rs     flags, chequeo de TTY, raíz de proyecto, arranque
src/model.rs    Item, Agent, Kind, Scope, State, Toggle
src/scan.rs     tabla de ubicaciones, escaneo, frontmatter, plugins, fusión y grupos
src/toggle.rs   estacionamiento, grupos, prevalidación, rollback
src/config.rs   edición jsonc (enabledPlugins y el arreglo plugins)
src/ui.rs       estado de la app, render y teclas
```
*Alternativa descartada:* un workspace con crate `core` y crate `tui`. Para un binario de este tamaño solo agrega ceremonia.

### 2. Ubicaciones guiadas por una tabla
Una tabla estática `const LOCATIONS: &[Location]` con `{agent, kind, base, sub, via}` describe todos los directorios de `item-discovery`. Las bases son: Claude `.claude`, OpenCode global `.config/opencode` y de proyecto `.opencode`, Cursor `.cursor`, compat `.agents` y `.codex`. El escáner recorre la tabla una vez por alcance (`home`, y `project` si existe y es distinto de `home`). Agregar un agente o un directorio se reduce a agregar filas.
*Alternativa descartada:* un trait por agente con su propio escáner, que repite la misma lógica tres veces.

### 3. Modelo de alternado
`Item.toggle` es un enum:
- `Files(Vec<PathBuf>)`: rutas actuales de todos los miembros, que en elementos simples es una sola.
- `ClaudePlugin { settings: PathBuf, key: String }`
- `OpencodePlugin { config: PathBuf, id: String }`
- `None(reason)`: hijos de plugin, symlinks rotos y cabeceras.

Estacionar una ruta: se busca la base conocida con el prefijo más largo y se calcula `base/.disabled/<rel>`. Para restaurar se quita el segmento `.disabled/`. No se guarda estado aparte, porque la ruta se puede derivar en ambos sentidos.

### 4. Grupos de skills compartidas
Después de escanear todo, se construye un índice `ruta real → miembros` sobre los elementos de tipo skill de **todas** las pestañas y alcances.
- Activos: la ruta real es `canonicalize(path)`.
- Estacionados: se lee el texto con `read_link` y se resuelve contra la **ruta original**, es decir, la ruta estacionada sin `.disabled/`. Si ese destino no existe, se prueba su equivalente estacionado. Así una skill compartida desactivada se reconoce como grupo y no como symlink roto.
- La carpeta real entra en el grupo solo si está dentro de una base conocida. Si no, solo se mueven los symlinks. Así no se tocan, por ejemplo, carpetas de repos en `~/dev`.

### 5. Movimientos con prevalidación y rollback
`toggle::apply(item)`:
1. Calcula todos los pares `(origen, destino)`.
2. Si algún destino existe, aborta sin mover nada (error `conflict`).
3. Crea los padres de los destinos con `create_dir_all`.
4. Ejecuta `std::fs::rename` en orden. Si uno falla, deshace los anteriores en orden inverso y devuelve el error, incluidas las rutas que no se pudieron deshacer.

Se usa `rename` porque mueve symlinks sin seguirlos, conserva el texto del link y es atómico en un mismo sistema de archivos. Si falla con `EXDEV`, no hay fallback de copiar y borrar: el spec pide no copiar.
*Alternativa descartada:* copiar y borrar, que es lento, puede perder datos si falla a medias y rompe los symlinks.

### 6. Edición de config con `jsonc-parser` (feature `cst`)
Se parsea el archivo a CST y se navega a `enabledPlugins` (creando el objeto si falta) o al arreglo `plugins`, se cambia solo el nodo afectado y se escribe `cst.to_string()`. Los comentarios, el orden y la sangría se conservan. Para leer JSON sin editar (`installed_plugins.json`, `.skill-lock.json` y los `plugin.json`) se usa `jsonc_parser::parse_to_value`, así que no hace falta `serde_json`.
*Alternativa descartada:* `serde_json` con `preserve_order`, que pierde comentarios y reformatea el archivo, algo que el usuario descartó.

Después de escribir un plugin de Claude, se recalcula el estado efectivo con la precedencia `local > project > user`. Si no cambió, se muestra `still enabled by <archivo>`.

### 7. Frontmatter con `yaml-rust2`
Se extrae el bloque entre la primera línea `---` y la siguiente `---`, se parsea con `YamlLoader::load_from_str` y se leen `name`, `description` y `version` como strings. Esto cubre escalares plegados (`>`, `|`) sin `serde`. Si el YAML es inválido, el elemento sigue listado con `invalid frontmatter`.
*Alternativa descartada:* parsear `clave: valor` a mano, que falla con descripciones multilínea, muy comunes en los SKILL.md.

### 8. TUI
- Ciclo: `ratatui::init()` y `ratatui::restore()`, porque `init` ya instala un hook de panic que restaura la terminal. Se dibuja, se espera a `crossterm::event::read()` y solo se atiende `KeyEventKind::Press`.
- Todo el estado de la UI vive en `struct App { items, tab, focus: List|Detail, expanded, selected, filter, mode: Normal|Search|Confirm(Item), detail_scroll, status }`. Se dibuja con `List`, `Tabs`, `Paragraph` con `scroll` y `Block`. Para el diálogo de confirmación se usa `Clear` y un área centrada.
- `$EDITOR`: `ratatui::restore()`, luego `Command::new(parte0).args(resto).arg(archivo).status()` y después `ratatui::init()` + `terminal.clear()`. Se usa `split_whitespace`. No se soportan comillas en `$EDITOR`.
- La selección se guarda por identidad (agente + ruta principal o clave del plugin), no por índice, para conservarla después de reescanear.
- TTY: `std::io::IsTerminal` en stdin y stdout antes de `init`.
- Flags: `std::env::args` a mano, porque son tres flags. *Alternativa descartada:* `clap`, una dependencia grande para tres flags.

### 9. Distribución con cargo-dist
- `Cargo.toml`: `name = "skills-manager"`, `edition = "2024"`, `license = "UNLICENSED"`, `publish = false` y `repository = "https://github.com/Yoyiyoniu/skills-manager"`. Se verificó que cargo compila con `license = "UNLICENSED"`.
- `dist init` genera `dist-workspace.toml` y `.github/workflows/release.yml`. Config: `installers = ["npm"]`, `npm-scope = "@yoyiyoniu"`, `npm-package = "skills-manager"`, `targets = ["x86_64-unknown-linux-musl", "aarch64-unknown-linux-musl"]`, `publish-jobs = ["npm"]`, `ci = "github"`.
- cargo-dist ya rechaza tags que no coinciden con la versión del crate, así que no hace falta código propio para eso.
- Si `dist plan` indica que aarch64-musl necesita un runner nativo, se agrega `[dist.github-custom-runners] aarch64-unknown-linux-musl = "ubuntu-24.04-arm"`.

### 10. Tests
Hay tests de integración con `tempfile::TempDir` como `home` y `project` falsos, organizados por spec: escaneo de la tabla de ubicaciones y fusión, grupos compartidos activos y estacionados, prevalidación de conflictos, rollback provocado con una carpeta de solo lectura, edición jsonc byte a byte y parseo de flags. Para la UI hay un test de render con `TestBackend` que verifica pestañas, cabeceras y marcadores. Los tests se escriben con la skill `test-driven-development` (ver tasks).

## Risks / Trade-offs

- [`npx skills update` reinstala en `~/.agents/skills` una skill que el usuario desactivó, porque el lockfile la sigue listando] → Al reactivarla habrá conflicto y la operación aborta con las dos rutas, sin pérdida de datos. Se documenta en el README.
- [Cursor vuelve a descargar un plugin de `cache` estacionado] → Se avisa en el detalle y en el diálogo, como pide el spec. No hay mitigación técnica sin un toggle nativo.
- [El instalador npm de cargo-dist descarga el binario de GitHub Releases. `bunx` podría bloquear un `postinstall`] → Hay una tarea de smoke test con `bunx` en un contenedor limpio tras el primer release. Si falla, se documenta `bun add -g --trust` en el README y se reporta antes de dar la tarea por cerrada.
- [`rename` falla entre sistemas de archivos distintos, por ejemplo con `~/.agents` en otro disco montado] → Se aborta con error y no se mueve nada. Es un caso raro porque las bases están en el mismo `$HOME`.
- [Los formatos de config de Claude Code, OpenCode o Cursor pueden cambiar] → Todo está en la tabla de ubicaciones y en `config.rs`. Un cambio de formato afecta un solo módulo.
- [Si Claude Code o OpenCode escriben su settings mientras la TUI lo edita, se puede perder el cambio de uno de los dos] → La ventana es mínima (se lee, edita y escribe en la misma operación). Se acepta.
- [La TUI muestra el estado de plugins de Claude solo para la raíz de proyecto actual] → Es esperado. El estado efectivo depende del proyecto.

## Migration Plan

No aplica migración: es un proyecto nuevo. Para retirarlo, basta con que el usuario reactive lo que desactivó (o mueva a mano las carpetas `.disabled/`) y desinstale el paquete npm. La herramienta no deja estado fuera de esas carpetas y de las claves de config que editó.
