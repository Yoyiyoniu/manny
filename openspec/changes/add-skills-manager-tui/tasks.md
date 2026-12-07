# Tasks

## 1. Proyecto y dependencias

- [x] 1.1 Ejecutar `cargo init --name skills-manager` en la raíz del repo (edición 2024). Verificar que `cargo run` imprime el hello world.
- [x] 1.2 Ejecutar `cargo add ratatui crossterm`. Verificar que `Cargo.toml` tiene `ratatui = "0.30"` y `crossterm = "0.29"`, y que `cargo tree -d -e normal | grep crossterm` no muestra dos versiones de crossterm.
- [x] 1.3 Ejecutar `cargo add jsonc-parser --features cst` y `cargo add yaml-rust2`, y luego `cargo add --dev tempfile`. Verificar con `cargo build` sin errores.
- [x] 1.4 Completar `[package]` con `license = "UNLICENSED"`, `publish = false`, `repository = "https://github.com/Yoyiyoniu/skills-manager"` y `description`, y agregar `.gitignore` con `/target`. Verificar que `cargo build` pasa y que `cargo publish --dry-run` se niega por `publish = false`.
- [x] 1.5 Crear los módulos vacíos `model.rs`, `scan.rs`, `toggle.rs`, `config.rs` y `ui.rs`, declarados en `main.rs`. Verificar con `cargo build`.

## 2. Arranque: flags, TTY y raíz de proyecto

- [x] 2.1 Cargar la skill `test-driven-development` y escribir el parseo manual de `--help/-h`, `--version/-V` y `--project <ruta>`, con salida 2 y `unknown argument: <x>` + uso para lo desconocido. Verificar con tests de los escenarios de "Flags de arranque" (spec `tui`).
- [x] 2.2 Implementar la raíz de proyecto: `--project` (error y salida distinta de 0 si no existe o no es directorio), si no la primera carpeta ancestro con `.git`, si no el cwd, y sin proyecto cuando es igual a home. Verificar con tests en TempDir de los cinco escenarios de "Raíz de proyecto" (spec `item-discovery`).
- [x] 2.3 Hacer el chequeo `IsTerminal` de stdin y stdout antes de iniciar la TUI, con salida 1 y el mensaje del spec. Verificar a mano: `cargo run > /tmp/x; echo $?` imprime 1 y la terminal queda intacta.

## 3. Descubrimiento de elementos basados en archivos

- [x] 3.1 Definir en `model.rs` `Item`, `Agent`, `Kind`, `Scope`, `State` (`Enabled`/`Disabled`/`Broken`), `Toggle` y `Source` según design §3. Verificar con `cargo build`.
- [x] 3.2 Escribir la tabla `LOCATIONS` (design §2) con las ubicaciones propias de Claude, OpenCode (solo carpetas en plural) y Cursor, y las de compatibilidad con su `via`. Verificar con un test que construye en TempDir un árbol con una entrada por fila y comprueba agente, tipo, alcance y `via` de cada una, y que `~/.config/opencode/skill/` en singular se ignora.
- [x] 3.3 Implementar el escaneo de skills (`<n>/SKILL.md`, ignorando carpetas sin SKILL.md), subagentes (`*.md`) y comandos (`**/*.md` en Claude, con nombre relativo sin `.md`). Verificar con los escenarios "Skill global de Claude", "Comando anidado de proyecto" y "Carpeta de skill sin SKILL.md".
- [x] 3.4 Implementar el frontmatter con `yaml-rust2` (design §7): name, description y version, con fallback al nombre de archivo y la marca `invalid frontmatter`. Verificar con los escenarios de descripción plegada multilínea y de frontmatter inválido.
- [x] 3.5 Escanear también `<base>/.disabled/<sub>` y marcar esos elementos como `Disabled`, ordenando cada grupo por nombre. Verificar con el escenario "Skill estacionada".
- [x] 3.6 Fusionar por ruta real dentro de cada pestaña, con ruta principal propia y la lista de todas las rutas. Verificar con el escenario "Symlink propio y compat apuntan a lo mismo", usando symlinks relativos reales en TempDir.
- [x] 3.7 Hacer el escaneo tolerante: ignorar carpetas inexistentes, mostrar un aviso por permisos y marcar `broken link` en symlinks rotos que no están estacionados. Verificar con los escenarios "Agente no instalado" y "Symlink roto", y con un test de carpeta `chmod 000`.

## 4. Descubrimiento de plugins

- [x] 4.1 Leer `installed_plugins.json` con `jsonc_parser::parse_to_value` y filtrar por scope y `projectPath`. Si el archivo es inválido, mostrar un aviso. Verificar con los escenarios "Plugin de usuario", "Plugin local de otro proyecto" y "installed_plugins.json ausente o inválido".
- [x] 4.2 Calcular el estado efectivo de los plugins de Claude con la precedencia `settings.local.json > settings.json (proyecto) > ~/.claude/settings.json`, donde una clave ausente cuenta como apagado. Verificar con los tres escenarios de "Estado efectivo de plugins de Claude Code".
- [x] 4.3 Leer el arreglo `plugins` de `opencode.jsonc`/`opencode.json` (con prioridad para `.jsonc`) en global y proyecto: ignorar `*` y los comodines, y calcular el apagado con `-id`. Verificar con los escenarios "Plugin npm en config global", "Plugin apagado por prefijo" y "Config con comentarios".
- [x] 4.4 Escanear los plugins locales de OpenCode (`plugins/*`) y los de Cursor (`plugins/local/<id>`, `plugins/cache/<mkt>/<plugin>`, con origen `local`/`cache`), tomando el nombre del manifiesto. Verificar con los escenarios "Plugin local de OpenCode", "Plugin de marketplace de Cursor" y "Plugin local de Cursor".
- [x] 4.5 Listar los hijos de solo lectura de cada plugin (skills, agents y commands): en Claude desde `installPath` y en Cursor desde la carpeta de versión más reciente o `local/<id>`, marcando `installPath missing`. Verificar con los escenarios "Plugin con agente" e "installPath inexistente".
- [x] 4.6 Leer `~/.agents/.skill-lock.json` y adjuntar `source` y `sourceUrl` a las skills de `~/.agents/skills`. Verificar con un test que comprueba el `Source` del Item.

## 5. Edición de config conservando el formato

- [x] 5.1 Implementar en `config.rs` `set_enabled_plugin(path, key, bool)` con el CST de jsonc-parser, creando el archivo o `enabledPlugins` si faltan. Verificar con un test que parte de un settings con `hooks`, `permissions` y comentarios y comprueba que el diff es solo la línea del plugin (escenario "settings.json con otras claves").
- [x] 5.2 Implementar `add_disable_entry(path, id)` y `remove_disable_entries(path, id)` sobre el arreglo `plugins`. Verificar con los escenarios "Apagar un plugin npm" y "Encender un plugin npm" sobre un `.jsonc` con comentarios.
- [x] 5.3 Hacer que un JSON inválido aborte sin escribir y devuelva un error con la ruta. Verificar con el escenario "JSON inválido", comparando el archivo antes y después.

## 6. Activar y desactivar

- [x] 6.1 Implementar el cálculo de la ruta de estacionamiento con la base de prefijo más largo y la ruta inversa (design §3). Verificar con tests de ida y vuelta en las diez bases (cinco globales y cinco de proyecto).
- [x] 6.2 Construir los grupos de skills compartidas, activos y estacionados, con la carpeta real solo si está en una base conocida (design §4). Verificar con los escenarios "Desactivar una skill universal", "Grupo desactivado se muestra unido" y "Destino fuera de las bases conocidas".
- [x] 6.3 Implementar `toggle::apply` para `Files`: prevalidación de conflictos, `create_dir_all`, `rename` y rollback en orden inverso (design §5). Verificar con los escenarios "Desactivar un subagente de Claude", "Desactivar un comando anidado de proyecto", "Activar restaura la ruta original", "Symlink relativo", "Ya existe una skill con el mismo nombre", "Reactivar el grupo" y "Falla el tercer movimiento", provocando el fallo con un padre de solo lectura.
- [x] 6.4 Implementar el toggle de `ClaudePlugin` (el settings de su scope de instalación) y de `OpencodePlugin` (el config que lo declara), con el aviso `still enabled by <archivo>` cuando el estado efectivo no cambia. Verificar con los escenarios "Apagar un plugin de usuario" y "Otro archivo gana".
- [x] 6.5 Rechazar el toggle de hijos de plugin y de symlinks rotos con los mensajes del spec. Verificar con el escenario "Hijo de plugin", comprobando que el disco no cambia.

## 7. TUI

- [x] 7.1 Armar el ciclo `ratatui::init`/`restore` con `App` y el render de pestañas, la raíz o `no project`, la lista y el detalle, y la barra de teclas y estado. Verificar con un test de `TestBackend` 100x30 que comprueba `Claude Code`, `OpenCode`, `Cursor`, `Skills (`, `●` y `[G]` en el buffer (escenario "Arranque").
- [x] 7.2 Implementar la lista agrupada (orden Skills, Plugins, Agents, Commands, con solo Skills expandido al inicio), las filas con marcador, alcance y `via`, las filas desactivadas atenuadas y los plugins expandibles con hijos sangrados. Verificar con un test de `TestBackend` del escenario "Fila de skill compartida desactivada".
- [x] 7.3 Implementar la navegación: `↑↓`, `Tab`/`Shift+Tab` circulares, `Enter` para expandir, `→`/`←` para el foco y el scroll del detalle, y `q`/`Ctrl+C`. Verificar con tests sobre `App::on_key` de los escenarios "Cambio de pestaña circular" y "Foco en el detalle".
- [x] 7.4 Implementar el panel de detalle con los metadatos en el orden del spec, el origen (lockfile, marketplace o cache/local), la nota de cache de Cursor y el contenido con scroll. Verificar con un test de `TestBackend` del escenario "Skill instalada con npx skills" y otro de "Plugin de OpenCode por config".
- [x] 7.5 Implementar el toggle con `Espacio`, con diálogo de confirmación (lista de rutas o config, `Enter`/`Esc`) solo para plugins y grupos de más de un miembro, seguido de reescaneo conservando la selección por identidad. Verificar con tests de `App::on_key` de los escenarios "Subagente sin confirmación", "Skill compartida con confirmación", "Cancelar" y "Selección conservada".
- [x] 7.6 Implementar `Enter` para abrir `$EDITOR`: suspender, ejecutar con `split_whitespace` + archivo, restaurar y reescanear, con los mensajes `EDITOR is not set` y de error de lanzamiento. Verificar a mano con `EDITOR="nvim"` y con `EDITOR` sin definir (escenarios "Editor con argumentos" y "Sin EDITOR").
- [x] 7.7 Implementar la búsqueda con `/`: filtro en todas las pestañas, conteo en cada pestaña, grupos con coincidencias expandidos, `Enter` conserva el filtro y `Esc` lo borra. Verificar con tests de los escenarios "Filtro con conteo" y "Limpiar".
- [x] 7.8 Implementar `F5`: reescanear conservando pestaña, filtro y selección, o pasar la selección a una fila válida si el elemento desapareció. Verificar con un test del escenario "Elemento borrado por fuera".
- [x] 7.9 Verificar a mano la restauración de la terminal tras un panic, con un `panic!` temporal detrás de una tecla que se borra al terminar (escenario "Panic").

## 8. Distribución npm

- [x] 8.1 Instalar cargo-dist 0.34 (`cargo install cargo-dist --locked`) y ejecutar `dist init` con el installer npm, `npm-scope = "@yoyiyoniu"`, `npm-package = "skills-manager"`, los targets `x86_64-unknown-linux-musl` y `aarch64-unknown-linux-musl`, `publish-jobs = ["npm"]` y CI de GitHub. Verificar que existen `dist-workspace.toml` y `.github/workflows/release.yml`, y que `dist plan --tag v0.1.0` lista los dos targets y el paquete npm.
- [x] 8.2 Si `dist plan` o el primer run de CI marcan que aarch64-musl necesita un runner nativo, agregar `github-custom-runners` con `ubuntu-24.04-arm` y regenerar con `dist generate`. Verificar que `dist plan` pasa sin errores.
- [x] 8.3 Ejecutar `dist build --artifacts=global --tag v0.1.0` y revisar el `package.json` generado. Verificar que tiene `"name": "@yoyiyoniu/skills-manager"`, `"license": "UNLICENSED"` y un solo `bin` `skills-manager`.
- [x] 8.4 Escribir `README.md` con el uso (`npx`/`bunx @yoyiyoniu/skills-manager`, `--project`), la tabla de teclas, qué escanea, cómo funciona `.disabled/`, el riesgo de `npx skills update` y de los plugins de cache de Cursor, y los pasos de release. Verificar que cada comando del README corre tal como está escrito.
- [ ] 8.5 (Acción del usuario) Crear el repo `Yoyiyoniu/skills-manager` en GitHub, hacer push y crear en él el secreto `NPM_TOKEN`, un token de automatización de npm con permiso de publicar en `@yoyiyoniu`. Verificar que `gh secret list` muestra `NPM_TOKEN`.
- [ ] 8.6 Hacer push del tag `v0.1.0`. Verificar que el workflow termina en verde, que el GitHub Release tiene los dos binarios y sus checksums, y que `npm view @yoyiyoniu/skills-manager version` devuelve `0.1.0`.
- [ ] 8.7 Hacer un smoke test en contenedores limpios: `docker run --rm -it node:22-alpine npx -y @yoyiyoniu/skills-manager --version` y `docker run --rm -it oven/bun:alpine bunx @yoyiyoniu/skills-manager --version`, más la versión arm64 con `--platform linux/arm64` si qemu está disponible (si no, se deja anotado). Verificar que imprimen `skills-manager 0.1.0`. Si `bunx` falla por postinstall, documentar el workaround en el README y avisar al usuario.

## 9. Verificación integral

- [x] 9.1 Ejecutar `cargo test` y `cargo clippy --all-targets -- -D warnings`. Verificar que los dos pasan sin fallos ni warnings.
- [x] 9.2 Copiar `~/.claude`, `~/.config/opencode`, `~/.cursor` y `~/.agents` con `cp -a` a un HOME temporal y ejecutar `HOME=<tmp> cargo run`. Verificar a mano: listado de las tres pestañas, desactivar y reactivar una skill compartida (los tres miembros se mueven y regresan), un plugin de Claude (diff de una línea en settings.json) y un subagente, búsqueda y F5. En ningún momento se toca el HOME real.
- [x] 9.3 Delegar al subagente `code-auditor` la revisión de todos los archivos tocados (`src/*.rs`, `tests/*`, `Cargo.toml`, `dist-workspace.toml`, `README.md`). Verificar que `cargo test` sigue en verde después de sus cambios.

## 10. Eliminar elementos

- [x] 10.1 Implementar `trash.rs`: mover a `files/` con nombre único, `.trashinfo` freedesktop (ruta codificada, fecha) y restaurar para rollback. Verificar con tests de nombre repetido, contenido del `.trashinfo` y restauración.
- [x] 10.2 Agregar a `config.rs` la eliminación de plugins: entrada de `installed_plugins.json` por scope/projectPath, clave de `enabledPlugins` y entradas `id`/`-id` de OpenCode, conservando el formato. Verificar con tests de diff mínimo.
- [x] 10.3 Implementar `toggle::delete` para grupos de archivos, symlinks rotos y plugins por config, con todo o nada. Verificar con los escenarios de `item-removal`, incluido el rollback con un padre de solo lectura.
- [x] 10.4 En la TUI: `Supr` abre el diálogo rojo con lo que se elimina, `Enter` elimina y `Esc` cancela; los hijos de plugin se rechazan; el pie muestra las teclas que quepan. Verificar con tests de `App::on_key` y de render.

## Workflow follow-up

- Archivar el change con `/opsx:archive` cuando 8.6 y 8.7 estén verificados.
