# Herramientas de desarrollo — Tareas RPI

**Ruta:** Delegated direct **Estado:** Ready **Actualizado:** 2026-12-11

## Objetivo

Añadir recetas comunes de desarrollo con `just` y hooks Git con Lefthook, adaptados al backend Rust
y al frontend Vue/Inertia existentes. Documentar la instalación y los comandos sin cambiar la lógica
del producto ni los cambios pendientes del personalizador del widget.

## Tareas

- [x] Añadir un `justfile` con instalación, desarrollo, demo, formato, verificaciones, pruebas y
  build.
- [x] Añadir Lefthook como dependencia local y configurar pre-commit sin autofix ni chequeos
  frontend de todo el repositorio.
- [x] Configurar pre-push para la suite backend con SQLite, pruebas frontend y comprobación de
  tipos.
- [x] Documentar `just` y los hooks en `README.md` con una adición localizada.
- [x] Validar la sintaxis de las configuraciones y ejecutar las verificaciones relevantes.
- [x] Actualizar este registro con resultados y limitaciones observadas.

## Criterios de aceptación

- `just --list` muestra recetas claras para setup, desarrollo, demo, formato, comprobaciones,
  pruebas y build.
- Lefthook se instala mediante el `postinstall` normal de npm o con `just setup` y su script
  explícito `hooks:install`; no se usa `--force`.
- Pre-commit comprueba el formato Rust y pasa a `vp check` solo los archivos frontend staged que
  coinciden con el filtro.
- Pre-push ejecuta las pruebas backend documentadas con SQLite, `npm test` y `npm run types:check`.
- README explica la instalación/uso de `just`, los hooks y las comprobaciones principales.
- Se preservan los cambios existentes del personalizador; no se ejecuta `npm run check:fix` ni se
  crea un commit.

## Riesgos y límites

- `npm run check` presenta deuda de formato preexistente en numerosos archivos. No debe convertirse
  en una barrera de commit global ni corregirse como parte de esta tarea.
- Las pruebas SQLite generan datos bajo `storage/`; no se debe modificar la base local de
  desarrollo.
- Engram no está disponible en esta sesión; este registro queda en el repositorio.

## Evidencia

- `core.hooksPath` no está configurado. Antes de instalar Lefthook, `.git/hooks` no tenía hooks
  activos.
- `npm config get ignore-scripts` devolvió `true`, por lo que npm omitió el `postinstall` del
  paquete Lefthook durante `npm install`. `npm run hooks:install` terminó con código 0 y creó
  `.git/hooks/pre-commit` y `.git/hooks/pre-push` sin `--force`; `just setup` ejecuta ese fallback
  después de `npm install`.
- `npm ls lefthook --depth=0` confirmó `lefthook@2.3.2`; `package.json` y `package-lock.json`
  incluyen la dependencia y sus paquetes opcionales de plataforma.
- `just --list` mostró las recetas previstas; `npx lefthook validate` terminó con `all good`.
- `npx lefthook run pre-commit` terminó con código 0 y omitió ambos jobs porque no había archivos
  staged. No se prepararon cambios para ejecutar el hook.
- El comando del job frontend,
  `npm run check -- --no-error-on-unmatched-pattern resources/js/widget/relay.ts`, terminó con
  código 0. `cargo fmt --all -- --check` y `git diff --check` también terminaron con código 0.
- `npx lefthook run pre-push` terminó con código 0: 38 pruebas backend, 38 pruebas frontend y
  `npm run types:check` pasaron.
- No se ejecutó el `npm run check` global porque la verificación previa del repositorio reportó
  deuda de formato en unos 100 archivos. No se ejecutó autofix ni build.
- `npm install` reportó 24 hallazgos de auditoría (18 moderados y 6 altos); no se investigaron ni
  corrigieron porque están fuera del alcance.
- Se preservaron los cambios preexistentes del personalizador. No se prepararon archivos ni se creó
  un commit.
- La configuración existente usa npm, scripts `vp` y las pruebas backend SQLite documentadas; no se
  añadió un formateador frontend duplicado.