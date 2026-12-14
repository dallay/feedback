# Internacionalización de la app y el widget — Tareas RPI

**Ruta:** Delegated direct **Estado:** Ready **Actualizado:** 2026-12-10 **Diseño aprobado:**
`tmp/plans/2026-12-10-internationalization-design.md`
**Plan aprobado:** `tmp/plans/2026-12-10-internationalization-implementation-plan.md`

## Objetivo

Internacionalizar la aplicación propia y el widget embebido en inglés y español, con inglés inicial
en la app, selector persistente EN/ES y detección de idioma del navegador para el widget.

## Decisiones aprobadas

- La aplicación empieza en inglés. Un selector visible permite elegir `EN` o `ES` y persiste la
  selección en el almacenamiento local del navegador.
- El widget respeta `data-locale="en"` o `data-locale="es"`; si el atributo falta o no es válido,
  usa la primera preferencia compatible del navegador. Inglés es el fallback.
- El loader pasa el idioma al iframe mediante `?locale=en|es`; el iframe no depende de cookies de
  terceros.
- Los estados almacenados (`new`, `in progress`, `resolved`), respuestas HTTP, payloads, reglas de
  origen y datos de feedback no cambian.
- El formato de fecha usa el locale activo. Ambas interfaces actualizan el atributo `lang` del
  documento.
- Se usan catálogos TypeScript propios. No se añade dependencia, cambio Rust ni migración de base de
  datos.

## Tareas

- [x] Añadir catálogo bilingüe tipado, lectura segura de preferencia, locale reactivo y selector de
  idioma.
- [x] Traducir bienvenida, login, navegación, dashboard, proyectos, accesibilidad, estados visibles,
  errores y fechas.
- [x] Añadir detección/override de locale en `public/feedback-loader.js` y pasar el resultado al
  iframe.
- [x] Traducir el formulario del iframe, sus errores y mensajes de resultado sin presentar texto
  backend en inglés.
- [x] Añadir pruebas de lectura/selección de locale, traducciones y comportamiento del loader.
- [x] Documentar el contrato de `data-locale` en `README.md` sin alterar la guía existente de demo.
- [x] Ejecutar `npm test`, `npm run types:check` y `npm run build`; revisar los archivos
  modificados.

## Criterios de aceptación

- Sin una preferencia válida, la app muestra inglés; al seleccionar español, las páginas mantienen
  el idioma tras navegar y entre visitas.
- El widget elige correctamente inglés/español, soporta `data-locale` válido y usa inglés cuando no
  hay idioma compatible.
- Los textos accesibles, mensajes visibles y fechas siguen el locale activo.
- No se modifican valores de estado, contratos HTTP/API, persistencia, autenticación ni seguridad de
  orígenes.
- Las pruebas frontend, el chequeo de tipos y el build pasan.

## Riesgos y límites

- El loader es un script público independiente; sus etiquetas deben mantenerse alineadas con los
  catálogos TypeScript.
- No se traducen contenidos enviados por visitantes, documentación estática de la demo ni respuestas
  destinadas a consumidores directos de la API.
- El workspace no es un repositorio Git. No crear commits ni usar operaciones Git destructivas.
- El registro no se pudo espejar a Engram: la sesión no expone una interfaz de memoria.
- Desviación TDD: las pruebas se escribieron antes de implementar, pero no se ejecutaron en RED
  antes del primer cambio. Una reproducción posterior forzó inglés en el normalizador y confirmó un
  fallo regional; no reemplaza evidencia RED previa a la implementación.
- No se ejecutó smoke test visual en navegador. `npm test` valida el loader con un entorno Node
  simulado; el chequeo de tipos y el build verifican la integración Vue.
- Revisión independiente: no encontró regresiones de contrato ni hallazgos bloqueantes; señaló que
  no hay prueba integrada de `Widget.vue` para `?locale` y errores de API. Añadir cobertura de
  componente/flujo antes del despliegue.

## Evidencia

- Diseño revisado y aprobado por el usuario el 2026-12-10.
- Plan táctico revisado y aprobado por el usuario el 2026-12-10.
- `npm test` — 16 pruebas aprobadas, 0 fallidas.
- `npm run types:check` — aprobado.
- `npm run build` — aprobado; 1,342 módulos transformados.