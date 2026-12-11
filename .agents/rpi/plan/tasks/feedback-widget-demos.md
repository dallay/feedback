# Demos del widget de feedback — Tareas RPI

**Ruta:** Delegated direct
**Estado:** Working
**Actualizado:** 2026-12-11

## Objetivo

Crear una galería en inglés con cinco demos HTML independientes para mostrar el widget en sitios SaaS, tiendas, portafolios creativos, reservas de estudio y publicaciones/comunidades. El widget, el backend y sus contratos quedan fuera del alcance.

## Decisiones aprobadas

- La galería será la página de entrada en `demo/index.html` y enlazará a las cinco demos.
- La demo Marea existente se conservará, se traducirá al inglés y vivirá en `demo/marea.html`.
- Las cuatro demos nuevas serán páginas estáticas con identidades propias y enlaces de regreso a la galería.
- La dirección visual de la galería será un archivo de muestras, elegido en la página de decisión de Impeccable (`seed:3b3405b2f09fd6d0`).
- Todas las demos cargarán el loader real con `data-locale="en"`, un ID numérico de muestra y la URL de aplicación local configurable.
- Las cinco demos compartirán el mismo origen servido por `npm run demo`; las instrucciones distinguirán ese origen de `APP_URL`.
- No se añadirán dependencias ni se cambiarán el widget, el loader, el backend o el dashboard.

## Tareas

- [ ] Convertir la demo Marea existente en la primera página en inglés y enlazarla con la galería.
- [ ] Crear la galería con cinco enlaces accesibles y crear las cuatro páginas de ejemplo restantes con estilos propios.
- [ ] Documentar en `README.md` la galería, sus rutas y los pasos para autorizar el origen y configurar el snippet.
- [ ] Validar el contenido, los enlaces, la configuración del loader, la respuesta HTTP de cada ruta y la presentación responsive.
- [ ] Ejecutar el detector de Impeccable sobre los archivos modificados y comprobar el diff final.

## Criterios de aceptación

- `npm run demo` sirve una galería que enlaza a cinco páginas independientes.
- El contenido visible y los metadatos de la galería y de las cinco demos están en inglés.
- Cada demo contiene un único snippet del loader real con `data-locale="en"`, un ID numérico de ejemplo y una URL basada en `APP_URL`.
- Cada demo tiene una navegación de regreso y se sirve bajo el mismo origen; el README explica que se autoriza el origen del servidor de demos, no `APP_URL`.
- Las páginas son utilizables con teclado, muestran foco visible, se adaptan a móvil y respetan `prefers-reduced-motion`.
- No se inventan funciones, envíos, testimonios, métricas o afirmaciones del producto.
- No se modifica `public/feedback-loader.js`, el backend, el dashboard, dependencias ni archivos generados.

## Verificación y límites

- Inspección HTTP de la galería y las cinco rutas mediante el servidor local de demos.
- Revisión manual de idioma, snippets, enlaces, accesibilidad básica y capturas visuales en escritorio y móvil.
- `impeccable detect --json` sobre los archivos modificados y `git diff --check`.
- No ejecutar pruebas backend, build frontend ni suites de lógica del widget porque el cambio afecta solo HTML estático y documentación.
- Engram no está disponible en esta sesión; este registro queda en el repositorio.