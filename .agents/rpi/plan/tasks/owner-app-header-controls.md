# Controles del encabezado de la app del owner

## Ruta

Delegated direct. Implementar los menús de idioma y tema del prototipo en el layout de la app del
owner, con el almacenamiento de idioma existente, los tokens CSS actuales y componentes shadcn-vue.

## Tareas

1. Añadir pruebas focalizadas del tema y confirmar que falla una regresión de inicialización antes
   del primer render.
2. Implementar inicialización y persistencia de la preferencia, seguimiento del tema del sistema,
   sincronización entre pestañas e inicialización antes del primer render.
3. Confirmar la API oficial de `DropdownMenu` de shadcn-vue, agregar el componente y crear los
   controles del encabezado con etiquetas localizadas.
4. Ejecutar las pruebas del tema, la suite frontend, el chequeo de tipos, el build y el detector
   visual.

## Aceptación

- El menú de idioma muestra el código actual `EN`/`ES`, una etiqueta localizada, ambos idiomas
  disponibles y el indicador de selección; conserva la persistencia actual del locale.
- El menú de tema muestra solo un icono, refleja el tema resuelto con sol/luna y ofrece opciones
  localizadas Claro, Oscuro y Sistema con indicador de selección.
- El botón de tema tiene un nombre accesible que describe su acción en inglés y español.
- El tema empieza en Sistema, sigue los cambios del sistema operativo, guarda las preferencias
  explícitas en una clave con namespace y se aplica antes del primer render.
- El login sigue sin selector de idioma; el tema se aplica en las páginas de la app sin cambiar el
  widget.
- Las pruebas siguen RED → GREEN; no se crea ningún commit.

## Evidencia

- `i18n.ts` conserva `feedback.locale`; la nueva preferencia de tema usa `feedback.theme`.
- `LanguageMenu` y `ThemeSwitcher` están dentro de `AppLayout`; `Login.vue` y el selector de idioma
  existente en Welcome no cambian.
- La ruta pública `/embed/{project_id}` muestra `Widget`; la inicialización temprana y el fallback
  CSS mantienen ese widget en tema claro.
- `DropdownMenu` no estaba instalado al inicio; se agregó con el CLI de shadcn-vue. Se revisaron su
  documentación y el componente de opción radio, que muestra el check de selección.
- Las pruebas de inicialización en oscuro y del nombre accesible fallaron antes de sus cambios y
  pasaron después. Las seis pruebas de tema y las 25 pruebas de `npm test` pasan;
  `npm run types:check` y `npm run build` también pasan.
- `vp fmt --check` pasa en los cuatro archivos nuevos del selector y tema. `npm run check` aún
  reporta problemas de formato en 97 archivos del repositorio; no ejecuté el autoformateo global
  para evitar cambios fuera del alcance.
- El smoke test de los controles en Chrome cambió a español, verificó la persistencia del idioma, el
  nombre accesible localizado, los modos oscuro y Sistema, y el cambio del sistema de oscuro a
  claro. En el viewport móvil de 390 px no hubo desbordamiento ni errores de página; se revisaron
  capturas de ambos menús.
- El detector visual reportó únicamente la advertencia preexistente de la fuente Geist en
  `resources/css/app.css:2`.
- Estado: Ready.