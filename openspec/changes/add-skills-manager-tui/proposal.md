# Proposal

## Why

Las skills, plugins, subagentes y comandos de los agentes de IA están repartidos en muchas carpetas y archivos de config: `~/.claude/*`, `~/.config/opencode/*`, `~/.cursor/*`, `~/.agents/skills` y sus equivalentes por proyecto. Hoy, para ver qué está cargado o apagar algo sin borrarlo, hay que moverse a mano entre symlinks, `settings.json` y `opencode.jsonc`. Una sola TUI que liste todo y active o desactive en un paso quita ese trabajo, y publicarla en npm permite usarla sin compilar con `npx`/`bunx`.

## What Changes

- Nuevo binario Rust `skills-manager` (crate `skills-manager`, edición 2024). La TUI usa `ratatui` y `crossterm`, ambas agregadas con `cargo add ratatui crossterm`.
- Descubre elementos de **Claude Code**, **OpenCode** y **Cursor**, de cuatro tipos (**skills**, **plugins**, **subagentes** y **comandos slash**) y en dos alcances: **global** (`~`) y **proyecto** (la raíz git del cwd, que se puede sobrescribir con `--project <ruta>`).
- Muestra también los elementos que un agente lee de directorios compartidos (`~/.claude/*`, `~/.agents/skills`, `~/.codex/skills`), marcados como `via .claude`, `via .agents` o `via .codex`.
- Inspecciona cada elemento: metadatos, contenido completo con scroll, ruta real y origen del symlink. También lo abre en `$EDITOR`.
- Activa y desactiva **moviendo** el archivo o carpeta a una carpeta `.disabled/` junto al agente. Esa carpeta replica la ruta original, así que restaurar no necesita un archivo de estado. Hay una excepción: los plugins de marketplace o npm de Claude Code y OpenCode se apagan editando su config en el sitio, con edición quirúrgica que conserva comentarios y formato.
- Desactivar una skill compartida (symlink a `~/.agents/skills`) la apaga en **todos** los agentes, porque mueve la carpeta real y todos los symlinks que apuntan a ella.
- Solo TUI. No hay subcomandos, solo los flags `--help`, `--version` y `--project <ruta>`. La interfaz está en inglés y se maneja con flechas.
- Se distribuye con **cargo-dist** (installer npm) como `@yoyiyoniu/skills-manager`, con binarios Linux musl para x86_64 y aarch64. Un tag `vX.Y.Z` en GitHub Actions dispara el GitHub Release y el publish a npm.
- Elimina skills, subagentes, comandos y plugins con la tecla `Supr`, tras confirmar: los archivos van a la papelera del sistema (freedesktop) y los plugins de marketplace o npm se quitan de su config.
- Fuera de alcance en v1: instalar, copiar entre agentes, subcomandos no interactivos, macOS, Windows, i18n, licencia y publicar en crates.io.

## Capabilities

### New Capabilities
- `item-discovery`: dónde y cómo se encuentran las skills, plugins, subagentes y comandos de cada agente en cada alcance. Cubre los directorios de compatibilidad, el contenido de los plugins y cómo se detecta si un elemento está activo o desactivado.
- `item-toggle`: activar y desactivar elementos con la carpeta de estacionamiento o con la edición de config de los plugins, incluidas las skills compartidas por symlink, los conflictos y el rollback ante fallos.
- `item-removal`: eliminar elementos, ya sea mandando archivos y carpetas a la papelera del sistema o quitando plugins de su config, con todo o nada ante fallos.
- `tui`: la interfaz de terminal. Cubre layout, pestañas, lista agrupada, panel de detalle, teclas, búsqueda, confirmaciones, `$EDITOR`, refresco y flags de arranque.
- `npm-distribution`: empaquetado, targets, release y publicación en npm para ejecutar con `npx`/`bunx`.

### Modified Capabilities
<!-- Ninguna: el proyecto no tiene specs previas. -->

## Impact

- Proyecto nuevo, sin código previo. Se crean `Cargo.toml`, `src/`, `dist-workspace.toml`, `.github/workflows/release.yml` y `README.md`.
- Dependencias: `ratatui` 0.30, `crossterm` 0.29 (la misma versión que re-exporta ratatui), `jsonc-parser` (feature `cst`) y un parser YAML para el frontmatter. Para desarrollo, `tempfile`.
- Toca archivos del usuario fuera del repo: mueve carpetas y archivos dentro de `~/.claude`, `~/.config/opencode`, `~/.cursor`, `~/.agents` y sus equivalentes en el proyecto, y edita `~/.claude/settings.json`, `.claude/settings*.json` y `opencode.json(c)`.
- Servicios externos: GitHub Releases del repo `Yoyiyoniu/skills-manager` y el registro npm (scope `@yoyiyoniu`, secreto `NPM_TOKEN`).
