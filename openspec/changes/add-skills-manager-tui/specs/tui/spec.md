# Spec Delta

## Purpose

La interfaz de terminal (en inglés, manejada con flechas) para recorrer los elementos de cada agente, inspeccionarlos, abrirlos en `$EDITOR` y activarlos o desactivarlos.

## ADDED Requirements

### Requirement: Flags de arranque
El binario `skills-manager` SHALL aceptar solo `--help`/`-h`, `--version`/`-V` y `--project <ruta>`. `--help` SHALL imprimir el uso y salir con 0. `--version` SHALL imprimir `skills-manager <versión>` y salir con 0. Un flag desconocido o `--project` sin valor SHALL imprimir el error y el uso en stderr y salir con 2. Sin flags SHALL abrir la TUI.

#### Scenario: Versión
- **WHEN** se ejecuta `skills-manager --version` con la versión 0.1.0
- **THEN** stdout es `skills-manager 0.1.0` y el código de salida es 0

#### Scenario: Flag desconocido
- **WHEN** se ejecuta `skills-manager list`
- **THEN** stderr muestra `unknown argument: list` y el uso, y el código de salida es 2

### Requirement: Requiere terminal interactiva
Si stdin o stdout no son una TTY, el sistema SHALL imprimir `skills-manager requires an interactive terminal` en stderr y salir con 1, sin cambiar el modo de la terminal.

#### Scenario: Salida redirigida
- **WHEN** se ejecuta `skills-manager > out.txt`
- **THEN** sale con 1 y la terminal queda sin cambios

### Requirement: Restaurar la terminal
Al salir, sea normal o por panic, el sistema SHALL restaurar la terminal: salir de la pantalla alternativa, desactivar el modo raw y mostrar el cursor.

#### Scenario: Panic
- **WHEN** ocurre un panic con la TUI abierta
- **THEN** la terminal queda en modo normal y el mensaje del panic se imprime en stderr

### Requirement: Layout de pestañas, lista y detalle
La pantalla SHALL tener: arriba una fila de pestañas `Claude Code`, `OpenCode` y `Cursor`, más la raíz de proyecto o `no project`. Al centro, a la izquierda, la lista de la pestaña activa y, a la derecha, el panel de detalle del elemento seleccionado. Abajo, una barra con las teclas disponibles en el modo actual y el último mensaje de estado. Al arrancar, la pestaña activa SHALL ser `Claude Code`.

#### Scenario: Arranque
- **WHEN** se abre la TUI
- **THEN** está activa la pestaña `Claude Code`, la selección está en la primera fila y la barra inferior muestra las teclas

### Requirement: Lista agrupada por tipo
La lista SHALL tener cuatro grupos, en este orden: `Skills`, `Plugins`, `Agents` y `Commands`. Cada cabecera SHALL mostrar el total de elementos entre paréntesis. Al abrir, solo `Skills` SHALL estar expandido. Cada fila SHALL mostrar un marcador de estado (`●` activo, `○` desactivado, `✗` symlink roto), el nombre, la etiqueta de alcance `[G]` o `[P]` y, si aplica, la etiqueta `via .claude`, `via .agents` o `via .codex`. Las filas desactivadas SHALL verse atenuadas.

#### Scenario: Fila de skill compartida desactivada
- **WHEN** la skill global `remotion` vista por Cursor desde `~/.agents/skills` está desactivada
- **THEN** su fila muestra `○ remotion [G] via .agents` atenuada

#### Scenario: Plugin expandido
- **WHEN** se expande un plugin
- **THEN** sus hijos aparecen sangrados bajo él, con el marcador de estado del plugin

### Requirement: Navegación con flechas
`↑` y `↓` SHALL mover la selección por las filas visibles. `Tab` y `Shift+Tab` SHALL cambiar a la pestaña siguiente o anterior, de forma circular. `Enter` sobre una cabecera de grupo o sobre un plugin SHALL expandirlo o colapsarlo. `→` sobre un elemento SHALL pasar el foco al panel de detalle, y `←` con el foco en el detalle SHALL devolverlo a la lista. `←` y `→` en otros contextos no SHALL hacer nada. `q` y `Ctrl+C` SHALL salir. `q` no sale mientras se escribe una búsqueda.

#### Scenario: Cambio de pestaña circular
- **WHEN** la pestaña activa es `Cursor` y se pulsa `Tab`
- **THEN** la pestaña activa pasa a `Claude Code`

#### Scenario: Foco en el detalle
- **WHEN** el foco está en el detalle y se pulsa `↓`
- **THEN** el contenido del detalle baja una línea y la selección de la lista no cambia

### Requirement: Panel de detalle
El panel SHALL mostrar en este orden: name, description, version, agent, type, scope, state, path principal, la ruta real si es symlink, las demás rutas fusionadas y el origen. Debajo, SHALL mostrar en texto plano y con scroll el contenido completo del archivo principal: `SKILL.md`, el `.md` o el manifiesto del plugin.

#### Scenario: Skill con symlink
- **WHEN** se selecciona `~/.claude/skills/find-skills`, un symlink a `~/.agents/skills/find-skills`
- **THEN** el detalle muestra las dos rutas y debajo el contenido de su `SKILL.md`

### Requirement: Origen en el detalle
El origen SHALL ser la entrada de `~/.agents/.skill-lock.json` (`source` y `sourceUrl`) en skills de `~/.agents/skills`, `marketplace`, `version` e `installPath` en plugins de Claude Code, `cache` o `local` en plugins de Cursor, y la ruta del archivo de config en plugins de OpenCode declarados en config. En los demás elementos no se muestra origen.

#### Scenario: Skill instalada con npx skills
- **WHEN** se selecciona una skill de `~/.agents/skills` que tiene entrada en `.skill-lock.json`
- **THEN** el detalle muestra su `source` y `sourceUrl`

#### Scenario: Plugin de OpenCode por config
- **WHEN** se selecciona un plugin declarado en `opencode.jsonc`
- **THEN** el detalle muestra la ruta del archivo de config que lo declara y no muestra contenido de archivo

### Requirement: Activar o desactivar con espacio
`Espacio` sobre un elemento SHALL alternar su estado según `item-toggle`. Si el elemento es un plugin o una skill de un grupo con más de un miembro, el sistema SHALL abrir antes un diálogo que liste cada ruta o archivo de config que va a cambiar. `Enter` confirma y `Esc` cancela. En cualquier otro caso el cambio SHALL aplicarse sin diálogo.

#### Scenario: Subagente sin confirmación
- **WHEN** se pulsa `Espacio` sobre un subagente activo que no es symlink
- **THEN** se desactiva de inmediato y su marcador pasa a `○`

#### Scenario: Skill compartida con confirmación
- **WHEN** se pulsa `Espacio` sobre una skill cuyo grupo tiene tres miembros
- **THEN** se abre un diálogo con las tres rutas, y nada se mueve hasta pulsar `Enter`

#### Scenario: Cancelar
- **WHEN** el diálogo está abierto y se pulsa `Esc`
- **THEN** el diálogo se cierra y nada cambia

### Requirement: Abrir en $EDITOR
`Enter` sobre un elemento que no es plugin ni cabecera SHALL suspender la TUI y ejecutar el comando de `$EDITOR` con el archivo principal como último argumento. Si `$EDITOR` tiene varias palabras, se separan por espacios. Al cerrarse el editor, SHALL restaurar la TUI y volver a escanear. Si `$EDITOR` no está definida o está vacía, SHALL mostrar `EDITOR is not set` sin suspender la TUI. Si el editor no se puede lanzar, SHALL mostrar el error.

#### Scenario: Editor con argumentos
- **WHEN** `EDITOR="code -w"` y se pulsa `Enter` sobre la skill `tdd`
- **THEN** se ejecuta `code -w <ruta>/tdd/SKILL.md` y la TUI vuelve cuando el comando termina

#### Scenario: Sin EDITOR
- **WHEN** `EDITOR` no está definida y se pulsa `Enter` sobre un comando
- **THEN** la barra muestra `EDITOR is not set` y la TUI sigue abierta

### Requirement: Búsqueda en todas las pestañas
`/` SHALL abrir un campo de búsqueda en la barra inferior. Cada tecla SHALL filtrar todas las pestañas por coincidencia de subcadena, sin distinguir mayúsculas, en el nombre o la descripción. Mientras haya filtro, cada pestaña SHALL mostrar entre paréntesis el número de coincidencias y los grupos con coincidencias SHALL verse expandidos. `Enter` SHALL cerrar el campo conservando el filtro. `Esc` SHALL borrar el filtro y cerrar el campo.

#### Scenario: Filtro con conteo
- **WHEN** se escribe `/aws` y hay 20 coincidencias en Claude Code, 0 en OpenCode y 20 en Cursor
- **THEN** las pestañas muestran `Claude Code (20)`, `OpenCode (0)` y `Cursor (20)`, y la lista solo tiene filas que coinciden

#### Scenario: Limpiar
- **WHEN** hay un filtro activo y se pulsa `Esc`
- **THEN** la lista vuelve a mostrar todos los elementos

### Requirement: Refresco con F5
`F5` SHALL volver a escanear todos los agentes y alcances. Debe conservar la pestaña activa, el filtro y la selección cuando el elemento siga existiendo. Si el elemento desapareció, la selección pasa a la fila de la misma posición o a la última.

#### Scenario: Elemento borrado por fuera
- **WHEN** se borra desde otra terminal la skill seleccionada y se pulsa `F5`
- **THEN** la skill desaparece de la lista y la selección queda en una fila válida

### Requirement: Avisos de plugins de cache de Cursor
El detalle de un plugin de Cursor con origen `cache` SHALL mostrar la nota `Cursor may re-download this plugin; disabling moves its folder`. El diálogo de confirmación de ese plugin SHALL repetirla.

#### Scenario: Desactivar plugin de cache
- **WHEN** se pulsa `Espacio` sobre el plugin `figma` de origen `cache`
- **THEN** el diálogo incluye la nota de reinstalación
