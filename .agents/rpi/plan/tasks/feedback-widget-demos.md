# Demos del widget de feedback — Tareas RPI

**Ruta:** Delegated direct **Estado:** Ready **Actualizado:** 2026-12-11

## Objetivo

Crear una galería en inglés con cinco demos HTML independientes para mostrar el widget en sitios
SaaS, tiendas, portafolios creativos, reservas de estudio y publicaciones/comunidades. El widget, el
backend y sus contratos quedan fuera del alcance.

## Decisiones aprobadas

- La galería será la página de entrada en `demo/index.html` y enlazará a las cinco demos.
- La demo Marea existente se conservará, se traducirá al inglés y vivirá en `demo/marea.html`.
- Las cuatro demos nuevas serán páginas estáticas con identidades propias y enlaces de regreso a la
  galería.
- La dirección visual de la galería será un archivo de muestras, elegido en la página de decisión de
  Impeccable (`seed:3b3405b2f09fd6d0`).
- Todas las demos cargarán el loader real con `data-locale="en"`, un ID numérico de muestra y la URL
  de aplicación local configurable.
- Las cinco demos compartirán el mismo origen servido por `npm run demo`; las instrucciones
  distinguirán ese origen de `APP_URL`.
- No se añadirán dependencias ni se cambiarán el widget, el loader, el backend o el dashboard.

## Tareas

- [x] Convertir la demo Marea existente en la primera página en inglés y enlazarla con la galería.
- [x] Crear la galería con cinco enlaces accesibles y crear las cuatro páginas de ejemplo restantes
  con estilos propios.
- [x] Documentar en `README.md` la galería, sus rutas y los pasos para autorizar el origen y
  configurar el snippet.
- [x] Validar el contenido, los enlaces, la configuración del loader, la respuesta HTTP de cada ruta
  y la presentación responsive.
- [x] Ejecutar el detector de Impeccable y comprobar el diff final; el gate devolvió `GATE: ERROR`
  por una desconexión de Chrome y no se repitió.
- [x] Documentar el sistema visual acotado a `demo/` en `DESIGN.md` y `.impeccable/design.json`.

## Criterios de aceptación

- `npm run demo` sirve una galería que enlaza a cinco páginas independientes.
- El contenido visible y los metadatos de la galería y de las cinco demos están en inglés.
- Cada demo contiene un único snippet del loader real con `data-locale="en"`, un ID numérico de
  ejemplo y una URL basada en `APP_URL`; el ejemplo local usa `http://127.0.0.1:9305`.
- Cada demo tiene una navegación de regreso y se sirve bajo el mismo origen; el README explica que
  se autoriza el origen del servidor de demos, no `APP_URL`.
- Las páginas son utilizables con teclado, muestran foco visible, se adaptan a móvil y respetan
  `prefers-reduced-motion`.
- No se inventan funciones, envíos, testimonios, métricas o afirmaciones del producto.
- No se modifica `public/feedback-loader.js`, el backend, el dashboard, dependencias ni archivos
  generados.
- `DESIGN.md` y el sidecar describen solo la galería; no establecen reglas para el dashboard ni
  unifican las identidades de los cinco anfitriones.

## Verificación y límites

- Las seis páginas, las hojas de estilo, los iconos y las fuentes devolvieron HTTP `200` desde el
  servidor local de demos.
- La comprobación estática confirmó cinco enlaces, páginas en inglés, `data-locale="en"`, snippets
  válidos, enlaces de regreso y ausencia de la URL obsoleta `http://localhost:8000`.
- `copy-lint` pasó en las seis páginas con `0 FAIL` y `0 WARN`; `git diff --check` terminó sin
  errores.
- Se revisaron capturas de escritorio (`1440x900`) y móvil (`390x844`) para la galería y las cinco
  demos. Tras el ajuste de Marea se generaron capturas nuevas en
  `.impeccable/review/marea-final-verified/`; la galería se capturó en
  `.impeccable/review/gallery-final-verified/`.
- El YAML de `DESIGN.md` se parseó y los colores coinciden con `.impeccable/design.json`; el JSON
  también se parseó correctamente.
- El gate de `impeccable detect --json` devolvió `GATE: ERROR` por una desconexión de Chrome. No se
  repitió según las instrucciones de la skill.
- `http://localhost:8000/feedback-loader.js` no estaba disponible; no se verificó un envío real del
  widget. El servidor de demos sí estuvo disponible.
- No se ejecutaron pruebas backend, build frontend ni suites de lógica del widget porque el cambio
  afecta HTML estático y documentación.
- Engram no está disponible en esta sesión; este registro queda en el repositorio.