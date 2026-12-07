# Spec Delta

## Purpose

Activar y desactivar skills, plugins, subagentes y comandos sin borrarlos. Al desactivar, el elemento se mueve a una carpeta de estacionamiento junto a su agente; en los plugins que se manejan por config, se edita esa config sin tocar el resto del archivo.

## ADDED Requirements

### Requirement: Carpeta de estacionamiento junto a cada base
Desactivar un elemento basado en archivos SHALL moverlo de `<base>/<ruta relativa>` a `<base>/.disabled/<ruta relativa>`, creando las carpetas intermedias que falten. Las bases son `~/.claude`, `~/.config/opencode`, `~/.cursor`, `~/.agents`, `~/.codex`, y en proyecto `<raíz>/.claude`, `<raíz>/.opencode`, `<raíz>/.cursor`, `<raíz>/.agents` y `<raíz>/.codex`. Activarlo SHALL hacer el movimiento inverso.

#### Scenario: Desactivar un subagente de Claude
- **WHEN** se desactiva `~/.claude/agents/reviewer.md`
- **THEN** el archivo queda en `~/.claude/.disabled/agents/reviewer.md` y ya no existe en `~/.claude/agents/`

#### Scenario: Desactivar un comando anidado de proyecto
- **WHEN** se desactiva `<raíz>/.opencode/commands/deploy.md` y no existe `<raíz>/.opencode/.disabled/`
- **THEN** se crea `<raíz>/.opencode/.disabled/commands/` y el archivo queda ahí

#### Scenario: Activar restaura la ruta original
- **WHEN** se activa `~/.cursor/.disabled/skills/remotion/`
- **THEN** la carpeta vuelve a `~/.cursor/skills/remotion/` con el mismo contenido

### Requirement: Mover sin alterar el contenido
El movimiento SHALL ser un rename del sistema de archivos. El contenido, los permisos y el texto de los symlinks no SHALL cambiar. Si el rename falla, el elemento SHALL quedar en su ruta original y la barra de estado SHALL mostrar el error con la ruta.

#### Scenario: Symlink relativo
- **WHEN** se desactiva `~/.claude/skills/find-skills`, un symlink con texto `../../.agents/skills/find-skills`
- **THEN** el symlink estacionado conserva el texto `../../.agents/skills/find-skills`

#### Scenario: Rename imposible
- **WHEN** el rename falla, por ejemplo por permisos o por estar en otro sistema de archivos
- **THEN** no se copia ni se borra nada, el elemento sigue activo y se muestra el error

### Requirement: Skills compartidas se apagan en todos los agentes
Si una skill es un symlink, o es el destino de uno o más symlinks escaneados, el sistema SHALL tratar como un grupo la carpeta real y todos los symlinks escaneados que resuelven a ella, en las tres herramientas y en los dos alcances. Desactivar o activar cualquier miembro SHALL mover todos los miembros del grupo, cada uno dentro de su propia base.

#### Scenario: Desactivar una skill universal
- **WHEN** `~/.claude/skills/find-skills` y `~/.cursor/skills/find-skills` son symlinks a `~/.agents/skills/find-skills` y se desactiva desde la pestaña Claude Code
- **THEN** se mueven `~/.agents/skills/find-skills` a `~/.agents/.disabled/skills/find-skills`, `~/.claude/skills/find-skills` a `~/.claude/.disabled/skills/find-skills` y `~/.cursor/skills/find-skills` a `~/.cursor/.disabled/skills/find-skills`

#### Scenario: Reactivar el grupo
- **WHEN** se activa ese grupo desde cualquier pestaña
- **THEN** los tres elementos vuelven a sus rutas originales y los symlinks vuelven a resolver

#### Scenario: Destino fuera de las bases conocidas
- **WHEN** un symlink de skill apunta a una carpeta fuera de toda base de la lista de estacionamiento, por ejemplo `~/dev/mis-skills/x`
- **THEN** solo se mueven los symlinks del grupo y la carpeta real no se toca

### Requirement: Agrupar miembros ya desactivados
Para reconocer el grupo de una skill desactivada, el sistema SHALL resolver el texto de cada symlink estacionado contra su ruta original. Si ese destino no existe, SHALL usar su equivalente estacionado.

#### Scenario: Grupo desactivado se muestra unido
- **WHEN** `~/.claude/.disabled/skills/find-skills` tiene el texto `../../.agents/skills/find-skills` y existe `~/.agents/.disabled/skills/find-skills`
- **THEN** la skill se muestra desactivada y no como `broken link`, y activarla mueve los dos miembros

### Requirement: Todo o nada en operaciones de varios movimientos
Si un movimiento de un grupo falla, el sistema SHALL deshacer en orden inverso los movimientos ya hechos en esa operación y SHALL mostrar el error. Si deshacer también falla, SHALL mostrar cada ruta que quedó desplazada, con su ubicación actual.

#### Scenario: Falla el tercer movimiento
- **WHEN** al desactivar un grupo de tres miembros falla el tercer rename
- **THEN** los dos primeros vuelven a su ruta original y todo el grupo sigue activo

### Requirement: Conflicto al restaurar
Antes de mover nada, si alguna ruta de destino de una operación ya existe, el sistema SHALL abortar sin mover nada y mostrar las dos rutas en conflicto. Lo mismo aplica al desactivar, cuando la ruta de estacionamiento ya está ocupada.

#### Scenario: Ya existe una skill con el mismo nombre
- **WHEN** se activa `~/.claude/.disabled/skills/tdd` y ya existe `~/.claude/skills/tdd`
- **THEN** nada se mueve y la barra muestra `conflict: ~/.claude/skills/tdd already exists (from ~/.claude/.disabled/skills/tdd)`

### Requirement: Plugins de Claude Code por config
Activar o desactivar un plugin de Claude Code SHALL escribir `true` o `false` en `enabledPlugins["<nombre>@<marketplace>"]` del settings de su scope de instalación: `user` → `~/.claude/settings.json`, `project` → `<raíz>/.claude/settings.json`, `local` → `<raíz>/.claude/settings.local.json`. Si el archivo o el objeto `enabledPlugins` no existen, SHALL crearlos. La carpeta del plugin no se mueve.

#### Scenario: Apagar un plugin de usuario
- **WHEN** se desactiva `vercel@claude-plugins-official`, que tiene scope `user`
- **THEN** `~/.claude/settings.json` queda con `"vercel@claude-plugins-official": false` dentro de `enabledPlugins`

#### Scenario: Otro archivo gana
- **WHEN** tras escribir `false` en `~/.claude/settings.json`, `<raíz>/.claude/settings.json` sigue con ese plugin en `true`
- **THEN** el plugin se sigue mostrando activo y la barra muestra `still enabled by <raíz>/.claude/settings.json`

### Requirement: Plugins de OpenCode por config
Desactivar un plugin de OpenCode declarado en config SHALL agregar `"-<id>"` al final del arreglo `plugins` del mismo archivo donde está declarado. Activarlo SHALL quitar todas las entradas `"-<id>"` exactas de ese arreglo. Los plugins locales de `plugins/` se activan y desactivan moviéndolos, como cualquier elemento basado en archivos.

#### Scenario: Apagar un plugin npm
- **WHEN** se desactiva `opencode-foo`, declarado en `~/.config/opencode/opencode.jsonc` como `"plugins": ["opencode-foo"]`
- **THEN** el arreglo queda `["opencode-foo", "-opencode-foo"]`

#### Scenario: Encender un plugin npm
- **WHEN** se activa `opencode-foo` con el arreglo `["opencode-foo", "-opencode-foo"]`
- **THEN** el arreglo queda `["opencode-foo"]`

### Requirement: Edición de config que conserva el formato
Al editar `settings.json`, `settings.local.json`, `opencode.json` u `opencode.jsonc`, el sistema SHALL cambiar solo el valor o la entrada afectada. Comentarios, orden de claves, sangría y el resto del contenido SHALL quedar byte a byte iguales. Si el archivo no se puede parsear, SHALL abortar sin escribir y mostrar el error con la ruta.

#### Scenario: settings.json con otras claves
- **WHEN** se apaga un plugin en un `~/.claude/settings.json` que tiene `hooks`, `permissions` y comentarios
- **THEN** el diff del archivo es solo la línea de ese plugin dentro de `enabledPlugins`

#### Scenario: JSON inválido
- **WHEN** `opencode.json` tiene un error de sintaxis
- **THEN** el archivo no cambia y la barra muestra el error de parseo con la ruta

### Requirement: Elementos que no se pueden alternar
El sistema SHALL rechazar activar o desactivar hijos de un plugin, symlinks rotos y grupos de cabecera. En su lugar SHALL mostrar en la barra el motivo: `part of plugin <nombre>; toggle the plugin`, `broken link` o nada en el caso de una cabecera.

#### Scenario: Hijo de plugin
- **WHEN** se intenta alternar la skill hija `frontend-design` del plugin `vercel@claude-plugins-official`
- **THEN** nada cambia en disco y la barra muestra `part of plugin vercel@claude-plugins-official; toggle the plugin`

### Requirement: Refresco tras cada cambio
Después de cada operación de activar o desactivar, haya salido bien o mal, el sistema SHALL volver a escanear y la selección SHALL quedarse en el mismo elemento si sigue existiendo.

#### Scenario: Selección conservada
- **WHEN** se desactiva la skill seleccionada `tdd`
- **THEN** tras el reescaneo la selección sigue en `tdd`, ahora desactivada
