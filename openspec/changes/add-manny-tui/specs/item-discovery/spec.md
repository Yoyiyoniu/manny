# Spec Delta

## Purpose

Encontrar las skills, plugins, subagentes y comandos slash de Claude Code, OpenCode y Cursor, en alcance global y de proyecto, y decir de cada elemento si está activo o desactivado.

## ADDED Requirements

### Requirement: Raíz de proyecto
El sistema SHALL tomar como raíz de proyecto el valor de `--project <ruta>` si se pasa. Si no se pasa, SHALL subir desde el cwd hasta el primer directorio que contenga `.git` y, si no lo encuentra, SHALL usar el cwd. Si la raíz de proyecto es igual al directorio home, no SHALL haber alcance de proyecto.

#### Scenario: Cwd dentro de un repo git
- **WHEN** se ejecuta en `/repo/src/lib` sin `--project` y `/repo/.git` existe
- **THEN** la raíz de proyecto es `/repo`

#### Scenario: Sin repo git
- **WHEN** se ejecuta en `/tmp/x` sin `--project` y ningún ancestro tiene `.git`
- **THEN** la raíz de proyecto es `/tmp/x`

#### Scenario: Flag explícito
- **WHEN** se ejecuta con `--project /otro/repo`
- **THEN** la raíz de proyecto es `/otro/repo` aunque el cwd esté en otro repo git

#### Scenario: Raíz igual a home
- **WHEN** la raíz de proyecto resuelta es el directorio home
- **THEN** solo se listan elementos con alcance global y ninguno aparece dos veces

#### Scenario: Ruta de --project inexistente
- **WHEN** `--project` apunta a una ruta que no existe o no es un directorio
- **THEN** el programa termina con código distinto de 0 y un mensaje de error en stderr, sin abrir la TUI

### Requirement: Ubicaciones propias de Claude Code
El sistema SHALL descubrir para Claude Code, con `<base>` = `~` (global) o la raíz de proyecto (proyecto): skills en `<base>/.claude/skills/<nombre>/SKILL.md`, subagentes en `<base>/.claude/agents/<nombre>.md` y comandos en `<base>/.claude/commands/**/*.md`. El nombre de un comando es su ruta relativa a `commands/` sin la extensión `.md`.

#### Scenario: Skill global de Claude
- **WHEN** existe `~/.claude/skills/tdd/SKILL.md`
- **THEN** la pestaña Claude Code muestra una skill `tdd` con etiqueta `[G]`

#### Scenario: Comando anidado de proyecto
- **WHEN** existe `<raíz>/.claude/commands/frontend/component.md`
- **THEN** la pestaña Claude Code muestra un comando `frontend/component` con etiqueta `[P]`

#### Scenario: Carpeta de skill sin SKILL.md
- **WHEN** existe `~/.claude/skills/vacia/` sin `SKILL.md`
- **THEN** no se lista como skill

### Requirement: Plugins de Claude Code
El sistema SHALL listar como plugins de Claude Code las entradas de `~/.claude/plugins/installed_plugins.json`. Las de `scope` `user` son globales y las de `scope` `project` o `local` son de proyecto solo si su `projectPath` es igual a la raíz de proyecto; las de otros proyectos no se listan. El nombre mostrado es la clave del plugin (`nombre@marketplace`).

#### Scenario: Plugin de usuario
- **WHEN** `installed_plugins.json` contiene `"vercel@claude-plugins-official"` con `scope: "user"`
- **THEN** la pestaña Claude Code muestra el plugin `vercel@claude-plugins-official` con `[G]`

#### Scenario: Plugin local de otro proyecto
- **WHEN** una entrada tiene `scope: "local"` y `projectPath` distinto de la raíz de proyecto
- **THEN** esa entrada no se lista

#### Scenario: installed_plugins.json ausente o inválido
- **WHEN** el archivo no existe o no es JSON válido
- **THEN** no se listan plugins de Claude Code, y en el segundo caso se muestra un aviso con la ruta en la barra de estado

### Requirement: Ubicaciones propias de OpenCode
El sistema SHALL descubrir para OpenCode, con `<base>` = `~/.config/opencode` (global) o `<raíz>/.opencode` (proyecto): skills en `<base>/skills/<nombre>/SKILL.md`, subagentes en `<base>/agents/<nombre>.md`, comandos en `<base>/commands/<nombre>.md` y plugins locales en cada archivo o carpeta directa de `<base>/plugins/`. No SHALL escanear las carpetas en singular (`skill/`, `agent/`, `command/`, `plugin/`).

#### Scenario: Agente global de OpenCode
- **WHEN** existe `~/.config/opencode/agents/reviewer.md`
- **THEN** la pestaña OpenCode muestra un subagente `reviewer` con `[G]`

#### Scenario: Carpeta en singular ignorada
- **WHEN** existe `~/.config/opencode/skill/srs-ieee/SKILL.md` y no existe `~/.config/opencode/skills/`
- **THEN** la pestaña OpenCode no muestra `srs-ieee`

#### Scenario: Plugin local de OpenCode
- **WHEN** existe la carpeta `~/.config/opencode/plugins/ponytail/`
- **THEN** la pestaña OpenCode muestra un plugin `ponytail` con `[G]`

### Requirement: Plugins de OpenCode declarados en config
El sistema SHALL listar como plugins de OpenCode los IDs del arreglo `plugins` de `opencode.jsonc` u `opencode.json`, en `~/.config/opencode/` (global) y en la raíz de proyecto (proyecto). Si existen los dos, SHALL usar `opencode.jsonc`. Las entradas `*` y los comodines (que terminan en `*`) no son plugins y no se listan.

#### Scenario: Plugin npm en config global
- **WHEN** `~/.config/opencode/opencode.json` contiene `"plugins": ["opencode-foo"]`
- **THEN** la pestaña OpenCode muestra el plugin `opencode-foo` con `[G]`, activo

#### Scenario: Plugin apagado por prefijo
- **WHEN** el arreglo `plugins` contiene `"opencode-foo"` y después `"-opencode-foo"`
- **THEN** el plugin `opencode-foo` se lista una sola vez, desactivado

#### Scenario: Config con comentarios
- **WHEN** `opencode.jsonc` tiene comentarios y comas finales
- **THEN** se lee sin error

### Requirement: Ubicaciones propias de Cursor
El sistema SHALL descubrir para Cursor, con `<base>` = `~/.cursor` (global) o `<raíz>/.cursor` (proyecto): skills en `<base>/skills/<nombre>/SKILL.md`, subagentes en `<base>/agents/<nombre>.md`, comandos en `<base>/commands/<nombre>.md` y plugins en `<base>/plugins/local/<id>/` y `<base>/plugins/cache/<marketplace>/<plugin>/`.

#### Scenario: Plugin de marketplace de Cursor
- **WHEN** existe `~/.cursor/plugins/cache/cursor-public/figma/<sha>/`
- **THEN** la pestaña Cursor muestra un plugin `figma` con `[G]` y origen `cache`

#### Scenario: Plugin local de Cursor
- **WHEN** existe `~/.cursor/plugins/local/<id>/`
- **THEN** la pestaña Cursor muestra un plugin con origen `local` y el nombre de su manifiesto, o `<id>` si no hay manifiesto

### Requirement: Directorios de compatibilidad
El sistema SHALL mostrar en cada pestaña los elementos que ese agente lee de directorios de otros, etiquetados `via .claude`, `via .agents` o `via .codex`. OpenCode: skills de `.claude/skills` y `.agents/skills`. Cursor: skills de `.agents/skills`, `.claude/skills` y `.codex/skills`, y subagentes de `.claude/agents`. Aplica en `~` y en la raíz de proyecto. Claude Code no tiene directorios de compatibilidad.

#### Scenario: Skill de Claude vista por OpenCode
- **WHEN** existe `~/.claude/skills/tdd/SKILL.md`
- **THEN** la pestaña OpenCode muestra `tdd` con la etiqueta `via .claude`

#### Scenario: Skill universal vista por Cursor
- **WHEN** existe `~/.agents/skills/remotion/SKILL.md`
- **THEN** la pestaña Cursor muestra `remotion` con la etiqueta `via .agents`

### Requirement: Fusión por ruta real dentro de una pestaña
Dentro de una misma pestaña, el sistema SHALL juntar en una sola fila las entradas que resuelven a la misma ruta real (siguiendo symlinks). La fila SHALL usar como ruta principal la del directorio propio del agente si existe, y el detalle SHALL listar todas las rutas que la forman.

#### Scenario: Symlink propio y compat apuntan a lo mismo
- **WHEN** `~/.cursor/skills/remotion` es un symlink a `~/.agents/skills/remotion` y Cursor también lee `~/.agents/skills`
- **THEN** la pestaña Cursor muestra una sola fila `remotion`, con ruta principal `~/.cursor/skills/remotion` y las dos rutas en el detalle

### Requirement: Contenido de plugins
El sistema SHALL mostrar como hijos de solo lectura de cada plugin las skills (`skills/<n>/SKILL.md`), subagentes (`agents/*.md`) y comandos (`commands/*.md`) que contiene su carpeta. En Claude Code la carpeta es la `installPath` del plugin; en Cursor es la carpeta de versión más reciente por fecha de modificación dentro de `cache/<marketplace>/<plugin>/`, o la carpeta `local/<id>/`. Los plugins de OpenCode declarados en config no tienen hijos.

#### Scenario: Plugin con agente
- **WHEN** la `installPath` de `code-simplifier@claude-plugins-official` contiene `agents/code-simplifier.md`
- **THEN** el plugin se puede expandir y muestra el subagente hijo `code-simplifier`

#### Scenario: installPath inexistente
- **WHEN** la `installPath` de un plugin no existe en disco
- **THEN** el plugin se lista sin hijos y su detalle muestra `installPath missing`

### Requirement: Metadatos del elemento
El sistema SHALL leer `name`, `description` y `version` del frontmatter YAML de los archivos `.md` y `SKILL.md`, y de `.claude-plugin/plugin.json`, `.cursor-plugin/plugin.json` o `plugin.json` en los plugins. Si falta `name`, SHALL usar el nombre de la carpeta o del archivo. Un frontmatter inválido no SHALL ocultar el elemento.

#### Scenario: Frontmatter con description multilínea
- **WHEN** un `SKILL.md` tiene `description: >` seguido de dos líneas
- **THEN** la descripción mostrada es el texto plegado de esas dos líneas

#### Scenario: Frontmatter inválido
- **WHEN** el frontmatter de un `.md` no es YAML válido
- **THEN** el elemento se lista con su nombre de archivo, sin descripción, y el detalle muestra `invalid frontmatter`

### Requirement: Estado activo o desactivado
Un elemento basado en archivos SHALL estar desactivado si está bajo la carpeta de estacionamiento de su base (ver `item-toggle`) y activo en cualquier otro caso. Los desactivados SHALL listarse junto a los activos, en el mismo grupo y ordenados por nombre.

#### Scenario: Skill estacionada
- **WHEN** existe `~/.claude/.disabled/skills/tdd/SKILL.md`
- **THEN** la pestaña Claude Code muestra `tdd` desactivada, en orden alfabético dentro del grupo Skills

### Requirement: Estado efectivo de plugins de Claude Code
El estado de un plugin de Claude Code SHALL ser el valor booleano de su clave en `enabledPlugins` del archivo con más precedencia que la tenga: `<raíz>/.claude/settings.local.json`, luego `<raíz>/.claude/settings.json` y luego `~/.claude/settings.json`. Sin alcance de proyecto solo cuenta el último. Si ningún archivo tiene la clave, el plugin SHALL estar desactivado. No se leen los managed settings.

#### Scenario: Plugin apagado en settings de usuario
- **WHEN** `~/.claude/settings.json` contiene `"enabledPlugins": {"vercel@claude-plugins-official": false}` y ningún settings de proyecto tiene esa clave
- **THEN** el plugin `vercel@claude-plugins-official` se muestra desactivado

#### Scenario: Proyecto gana a usuario
- **WHEN** `~/.claude/settings.json` lo pone en `false` y `<raíz>/.claude/settings.json` lo pone en `true`
- **THEN** el plugin se muestra activo

#### Scenario: Sin entrada en ningún settings
- **WHEN** un plugin instalado no aparece en `enabledPlugins` de ningún settings leído
- **THEN** se muestra desactivado

### Requirement: Escaneo tolerante a errores
Si una carpeta no existe, el sistema SHALL ignorarla sin avisar. Si un archivo o carpeta no se puede leer por permisos, SHALL omitir ese elemento y mostrar un aviso con su ruta en la barra de estado. Un symlink roto fuera de las carpetas de estacionamiento SHALL listarse con estado `broken link` y no se puede activar ni desactivar.

#### Scenario: Agente no instalado
- **WHEN** no existe `~/.cursor`
- **THEN** la pestaña Cursor se muestra con grupos vacíos y no hay error

#### Scenario: Symlink roto
- **WHEN** `~/.claude/skills/x` apunta a una ruta que no existe y no está estacionada
- **THEN** se lista `x` como `broken link`
