# Spec Delta

## Purpose

Eliminar skills, subagentes, comandos y plugins de Claude Code, OpenCode y Cursor sin perder la posibilidad de recuperarlos: los archivos van a la papelera del sistema y los plugins de marketplace o npm se quitan de su config.

## ADDED Requirements

### Requirement: Archivos a la papelera del sistema
Eliminar un elemento basado en archivos SHALL mover cada ruta a `<papelera>/files/<nombre>` y crear `<papelera>/info/<nombre>.trashinfo` con su ruta original y la fecha, según la especificación freedesktop. La papelera es `$XDG_DATA_HOME/Trash`, o `~/.local/share/Trash` si esa variable no está definida. Si el nombre ya existe en la papelera, SHALL usar `<nombre>.2`, `<nombre>.3`, etc.

#### Scenario: Eliminar un subagente
- **WHEN** se elimina `~/.claude/agents/reviewer.md`
- **THEN** existe `~/.local/share/Trash/files/reviewer.md`, su `.trashinfo` tiene `Path=<ruta original>` y ya no existe en `~/.claude/agents/`

#### Scenario: Nombre repetido en la papelera
- **WHEN** ya existe `files/reviewer.md` en la papelera y se elimina otro `reviewer.md`
- **THEN** el segundo queda como `files/reviewer.md.2`

### Requirement: Qué se elimina de cada elemento
Una skill compartida SHALL eliminarse con todo su grupo: la carpeta real y todos los symlinks que la apuntan, sin tocar `~/.agents/.skill-lock.json`. Un elemento desactivado se elimina desde su carpeta `.disabled/`. Un symlink roto se elimina como symlink. Los plugins locales de OpenCode y los de Cursor se mandan a la papelera como carpeta.

#### Scenario: Skill compartida
- **WHEN** se elimina `find-skills`, con carpeta real en `~/.agents/skills` y symlinks desde `~/.claude/skills` y `~/.cursor/skills`
- **THEN** las tres rutas pasan a la papelera y la skill desaparece de todas las pestañas

### Requirement: Plugins por config
Eliminar un plugin de Claude Code SHALL quitar su entrada (mismo scope y, en `project` o `local`, mismo `projectPath`) de `~/.claude/plugins/installed_plugins.json`, quitar la clave del arreglo si queda vacío y quitar su clave de `enabledPlugins` en el settings de su scope. No SHALL tocar su `installPath`. Eliminar un plugin de OpenCode declarado en config SHALL quitar del arreglo `plugins` todas las entradas `<id>` y `-<id>`. Ambas ediciones conservan el resto del archivo.

#### Scenario: Plugin de Claude de usuario
- **WHEN** se elimina `vercel@claude-plugins-official` con scope `user`
- **THEN** su entrada ya no está en `installed_plugins.json` ni en `enabledPlugins` de `~/.claude/settings.json`, y la carpeta de su `installPath` sigue existiendo

#### Scenario: Plugin npm de OpenCode
- **WHEN** se elimina `opencode-foo` con el arreglo `["opencode-foo", "-opencode-foo", "otro"]`
- **THEN** el arreglo queda `["otro"]`

### Requirement: Todo o nada al eliminar
Si falla mover a la papelera alguna ruta de un grupo, el sistema SHALL devolver a su sitio las ya movidas, borrar sus `.trashinfo` y mostrar el error. Mover a otro sistema de archivos no SHALL copiar: falla con error.

#### Scenario: Falla el tercer miembro
- **WHEN** al eliminar un grupo de tres miembros falla el tercero
- **THEN** los dos primeros vuelven a su ruta original y la papelera no conserva sus `.trashinfo`

### Requirement: Hijos de plugin no se eliminan
Los hijos de un plugin no SHALL poder eliminarse por separado.

#### Scenario: Supr sobre un hijo
- **WHEN** se pulsa `Supr` sobre la skill hija `frontend-design` del plugin `vercel@claude-plugins-official`
- **THEN** nada cambia y la barra muestra `part of plugin vercel@claude-plugins-official; delete the plugin`
