# Personalizador visual del widget — Tareas RPI

**Ruta:** Delegated direct **Estado:** Ready **Actualizado:** 2026-12-11 **Diseño aprobado:**
`tmp/plans/2026-12-10-widget-customizer-design.md`
**Plan aprobado:** `tmp/plans/2026-12-10-widget-customizer-implementation-plan.md`

## Objetivo

Permitir que el owner adapte por proyecto el botón flotante y el panel de feedback para integrarlos
visualmente con los sitios de clientes. Los cambios se guardan en la base de datos y se aplican a
snippets ya instalados, con una vista previa en la pantalla del proyecto.

## Decisiones aprobadas

- Etiquetas del botón separadas para inglés y español; si faltan, se mantienen las etiquetas
  localizadas actuales.
- Colores de fondo y texto del botón, radio de esquinas (`0`, `8`, `16`, `24` o píldora) y posición
  en las cuatro esquinas.
- Colores de fondo, texto y acento del panel; ancho entre 320 y 520 px, con 380 px de valor inicial
  y límite responsive para móvil.
- Guardar diez campos opcionales tipados por proyecto. No se acepta CSS, HTML, clases ni URLs
  arbitrarias.
- El snippet sigue llevando solo el ID público del proyecto. `/embed/{id}` entrega la configuración
  al iframe, que la pasa al loader mediante `postMessage` validado por origen y emisor.
- La ruta de escritura requiere autenticación. La CSP, orígenes permitidos, API de envío y estados
  de feedback no cambian.
- Los proyectos existentes sin configuración conservan la apariencia actual.

## Tareas

- [x] Crear una migración forward-only y añadir los campos de apariencia nullable al modelo
  `Project`.
- [x] Añadir la ruta autenticada `PATCH /projects/{project_id}/appearance`, validar valores en el
  servidor y cubrir persistencia, invitado e inputs inválidos.
- [x] Pasar ajustes de apariencia a `Widget.vue` y mantener las cabeceras CSP actuales.
- [x] Crear el editor bilingüe y su vista previa reactiva en `Projects/Show.vue`.
- [x] Transmitir apariencia al loader con `postMessage` seguro; preservar locale, estilos
  predeterminados y envío de feedback.
- [x] Actualizar la documentación y ejecutar pruebas Rust, frontend, tipos, build y formato.

## Criterios de aceptación

- El owner puede guardar ajustes válidos; un usuario anónimo no puede cambiarlos.
- El servidor rechaza colores, posiciones, radios, etiquetas y anchos inválidos sin modificar la
  configuración persistida.
- El editor muestra una vista previa que sigue los valores mientras se editan.
- El widget publicado aplica los ajustes en botones y paneles existentes; la personalización de
  etiquetas respeta EN/ES y sus fallbacks.
- El loader ignora mensajes de otro origen o ventana y no aplica valores fuera del contrato.
- La CSP de `frame-ancestors`, la verificación de orígenes y el relay de envío existente siguen
  funcionando.
- Los proyectos anteriores mantienen los estilos actuales cuando los campos son nulos.

## Riesgos y límites

- El relay cruza la página del cliente y el iframe de la aplicación. Mantener las comprobaciones
  actuales de `event.source`, `event.origin` y el contrato permitido.
- No se añade control de cuentas ni `owner_id`; la aplicación sigue siendo de owner único, como el
  alcance existente.
- La sesión no ofrece interfaz de Engram para reflejar este registro.
- Corrección de revisión completada: los colores de panel configuran los tokens semánticos usados
  por título, texto, inputs y estados; los valores nulos no sobrescriben los tokens del tema.
- No crear commits; el usuario no los solicitó.

## Evidencia

- El usuario aprobó la nota de diseño y eligió delegar la implementación a `senior-dev`.
- `.agents/AGENTS.md`, el diseño y el plan aprobados se leyeron después de los primeros slices, no
  antes; la declaración anterior de que estaban revisados antes del código era incorrecta. La
  revisión confirmó que los colores de panel opcionales deben permanecer `NULL` para conservar los
  tokens CSS.
- `.agents/rpi/plan/tasks/` contiene este registro; `plan/tasks/` no existe, así que no hay
  migración ni colisión de registros que resolver.
- La sesión no ofrece interfaz de Engram; no se puede reflejar este registro en
  `rpi/widget-customizer/tasks`.
- El handler acepta `NULL` para los tres colores de panel y el editor mantiene esos valores nulos
  hasta que el owner seleccione un color.
- El test inicial recibió un error de compilación por pasar `String` a `Application::from`; esa
  salida no cuenta como RED. Los tres tests se escribieron antes del código de producción, pero no
  se ejecutaron válidamente antes de implementarlo; el requisito de secuencia RED previo al cambio
  no se cumplió inicialmente.
- RED de control: al retirar temporalmente la ruta PATCH y ejecutar
  `DB_CONNECTION=sqlite DATABASE_URL='sqlite://storage/app/test.sqlite?mode=rwc' cargo test --features laravel-rust/database-sqlite --test project_appearance`,
  el resultado real fue `0 passed; 3 failed`; las tres peticiones recibieron `404 Not Found`. La
  ruta se restauró inmediatamente después.
- GREEN: con la ruta restaurada, el mismo comando reportó `3 passed; 0 failed`, cubriendo guardado
  autenticado de los diez campos, rechazo de invitados sin modificación y errores de validación sin
  modificación.
- Embed RED:
  `DB_CONNECTION=sqlite DATABASE_URL='sqlite://storage/app/test.sqlite?mode=rwc' cargo test --features laravel-rust/database-sqlite --test widget`
  reportó `5 passed; 2 failed`; los nuevos casos fallaron porque faltaba la prop `appearance`.
- Embed GREEN: el mismo comando reportó `7 passed; 0 failed`, verificando los diez campos, los
  valores `null`, `frame-ancestors` y ausencia de `X-Frame-Options`.
- Appearance RED: `node --test resources/js/widget/appearance.test.ts` falló con
  `ERR_MODULE_NOT_FOUND` para `appearance.ts`; el runner no alcanzó a ejecutar assertions porque
  faltaba el módulo.
- Appearance GREEN: el mismo comando reportó `5` tests, `5` pass y `0` fail para defaults, etiquetas
  EN/ES y mapeos seguros de radio y posición.
- `npm run types:check` reportó primero conflictos de nombres y estrechamiento insuficiente; tras
  resolverlos, el comando terminó con código 0.
- `node --test resources/js/widget/appearance.test.ts` terminó con `5` tests, `5` pass y `0` fail
  después del refinamiento del resolver.
- RED de colores del panel:
  `DB_CONNECTION=sqlite DATABASE_URL='sqlite://storage/app/test.sqlite?mode=rwc' cargo test --features laravel-rust/database-sqlite --test project_appearance owner_can_save_appearance_without_overriding_panel_tokens`
  produjo `0 passed; 1 failed`, con respuesta `422` que marcaba los tres colores como requeridos.
- GREEN de colores del panel: el mismo test terminó con `1 passed; 0 failed`, y comprobó que los
  tres valores siguen `NULL`.
- Relay RED de campo inválido:
  `node --test --test-name-pattern='ignores each invalid style' resources/js/widget/relay.test.ts`
  produjo `0 passed; 1 failed`; el valor de fondo existente `#112233` se restableció incorrectamente
  a `#18181b`.
- Relay GREEN: `node --test resources/js/widget/relay.test.ts` terminó con `14` tests, `14` pass y
  `0` fail; `npm run types:check` terminó con código 0.
- Vista previa RED:
  `node --test --test-name-pattern='places the preview panel' resources/js/widget/appearance.test.ts`
  produjo `0 passed; 1 failed`, porque todavía no existía el mapeo de posición del panel.
- Vista previa GREEN: `node --test resources/js/widget/appearance.test.ts` terminó con `6` tests,
  `6` pass y `0` fail; `npm run types:check` terminó con código 0.
- El editor, la vista previa y las traducciones están en
  `resources/js/components/WidgetAppearanceEditor.vue`, `resources/js/pages/Projects/Show.vue`,
  `resources/js/i18n.ts`, `resources/js/widget/appearance.ts` y `resources/js/types/feedback.ts`.
- `cargo fmt -- --check` primero reportó diferencias solo en el test; `cargo fmt` las corrigió y la
  nueva ejecución de `cargo fmt -- --check` terminó con código 0.
- El cambio backend abarca
  `database/migrations/2026_12_10_233000_add_widget_appearance_to_projects.rs`,
  `src/models/project.rs`, `src/http/handlers/projects.rs`, `src/routes/web.rs` y
  `tests/project_appearance.rs`.
- Verificación integrada:
  `DB_CONNECTION=sqlite DATABASE_URL='sqlite://storage/app/test.sqlite?mode=rwc' cargo test --features laravel-rust/database-sqlite`
  terminó con `38 passed; 0 failed` en todos los targets.
- Verificación integrada final: `npm test` terminó con `36` tests, `36` pass y `0` fail.
- Verificación integrada: `npm run types:check`, `npm run build` y `cargo fmt -- --check` terminaron
  con código 0; `git diff --check` no reportó errores.
- `README.md` documenta en español la configuración y aclara que no es necesario modificar el
  snippet. El smoke visual confirmó texto contrastante en el botón y ausencia de desbordamiento con
  un viewport móvil real de 390 px.
- Corrección de revisión — RED:
  `node --test --test-name-pattern='maps custom panel colors' resources/js/widget/appearance.test.ts`
  terminó con código 1, `0` tests pasados y `1` fallido; la assertion recibió `undefined` donde
  esperaba la función `panelThemeStyles`.
- Corrección de revisión — GREEN: el mismo comando, tras implementar el mapeo, terminó con código 0,
  `1` test pasado y `0` fallidos; verificó los siete tokens semánticos y que los valores
  predeterminados no generan overrides.
- Verificación de la corrección: `npm test` terminó con `37` tests pasados y `0` fallidos;
  `npm run types:check` terminó con código 0; `npm run build` terminó con código 0 después de
  transformar `3,594` módulos.
- Verificación final del orquestador: backend SQLite `38 passed; 0 failed`; `npm test`
  `37 passed; 0 failed`; `npm run types:check`, `npm run build`, `cargo fmt -- --check` y
  `git diff --check` terminaron con código 0. El build transformó 3.594 módulos.
- El archivo temporal `storage/app/junie-widget-customizer-20261210.sqlite` se creó solo para la
  suite backend y se eliminó después; la base local `feedback` no se modificó.
- El smoke visual se ejecutó con un harness temporal del componente, no con sesión autenticada ni
  guardado contra el backend. La instancia local no se migró ni reinició; para probar allí, aplicar
  la migración nueva y reiniciar el backend, que incluye `feedback-loader.js` al compilar.
- Archivos modificados: `README.md`, `public/feedback-loader.js`, `resources/js/i18n.ts`,
  `resources/js/pages/Projects/Show.vue`, `resources/js/pages/Widget.vue`,
  `resources/js/types/feedback.ts`, `resources/js/widget/relay.test.ts`,
  `src/http/handlers/projects.rs`, `src/http/handlers/widget.rs`, `src/models/project.rs`,
  `src/routes/web.rs`, `tests/widget.rs`.
- Archivos nuevos: `database/migrations/2026_12_10_233000_add_widget_appearance_to_projects.rs`,
  `resources/js/components/WidgetAppearanceEditor.vue`, `resources/js/widget/appearance.test.ts`,
  `resources/js/widget/appearance.ts`, `tests/project_appearance.rs`.
- Se actualizó el registro RPI preexistente `.agents/rpi/plan/tasks/widget-customizer.md`; no se
  creó un segundo registro.
- Corrección visual RED: `node --test resources/js/widget/appearance.test.ts` terminó con `6`
  pruebas pasadas y `2` fallidas porque faltaban el color de texto contrastante y su token
  semántico.
- Corrección visual GREEN: el mismo comando terminó con `8` pruebas pasadas y `0` fallidas; cubre
  acentos oscuros, claros y el fallback del tema.
- Chrome verificó el harness del editor a `1440×1200` y `390×1100`. En móvil, `documentWidth` fue
  `390` y ambas tarjetas midieron `342` px; la vista previa mostró texto `oklch(0.985 0 0)` sobre
  acento `oklch(0.205 0 0)`.
- Validación final de esta corrección: `npm test` reportó `38` aprobadas, `npm run types:check` y
  `npm run build` terminaron con código `0`; `impeccable detect` no encontró hallazgos.

## Progreso

- [x] Persistencia y validación autenticada de los diez campos.
- [x] Prop `appearance` en el embed y cobertura de CSP y valores nulos.
- [x] Funciones de apariencia, editor bilingüe y vista previa.
- [x] Relay de apariencia validado y estilos seguros en el loader.
- [x] Documentación y verificación integrada.
- [x] Smoke visual en escritorio y móvil; contraste confirmado y sin desbordamiento horizontal.