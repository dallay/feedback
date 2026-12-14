---
name: "Archivo de muestras"
description: "Lenguaje visual de la galería de integración del widget en demo/."
colors:
  ground: "#193b43"
  stock: "#f8f2e7"
  ink: "#193b43"
  muted: "#38595d"
  clay: "#bd4a32"
  sage: "#416258"
  ochre: "#d8c38b"
  rule: "rgb(248 242 231 / 28%)"
typography:
  display:
    fontFamily: "Bodoni Moda, serif"
    fontSize: "clamp(3.2rem, 4vw, 3.75rem)"
    fontWeight: 400
    lineHeight: 0.96
    letterSpacing: "-0.025em"
  body:
    fontFamily: "Source Sans 3, sans-serif"
    lineHeight: 1.5
  card-title:
    fontFamily: "Source Sans 3, sans-serif"
    fontSize: "1.125rem"
    fontWeight: 600
    lineHeight: 1.1
spacing:
  content-width: "1280px"
  nav-height: "72px"
  section-top: "120px"
  section-bottom: "72px"
---

# Sistema visual: Archivo de muestras

## Overview

**Creative North Star:** “Archivo de muestras”

`DESIGN.md` describe solamente la galería `demo/index.html` y sus cinco páginas anfitrionas
estáticas bajo `demo/`. El campo teal, el papel cálido y los acentos de arcilla, salvia y ocre
enmarcan las muestras; Bodoni Moda da carácter a los títulos y Source Sans 3 mantiene legibles el
texto y las etiquetas. Este lenguaje pertenece a la galería: no define el sistema visual del
dashboard ni de la app propietaria.

Marea, Shop, Portfolio, Studio y Fieldnotes conservan identidades visuales propias; sus paletas,
tipografías y composiciones no se unifican con las del índice. Lo que comparten es el patrón de
integración del widget y la presentación como páginas estáticas de ejemplo. La interacción de la
galería se comunica con enlaces, subrayados y foco visible; la animación de entrada se ejecuta solo
con `prefers-reduced-motion: no-preference`.

**Key Characteristics:**

- El índice reúne cinco contextos anfitriones para comparar cómo encaja el widget.
- En escritorio amplio, las cinco muestras ocupan una fila; en móvil, la lista pasa a una columna.
- La paleta y la tipografía de la galería no se aplican como sistema común a los cinco anfitriones.
- El foco y los enlaces indican interacción; la animación respeta la preferencia de movimiento
  reducido.

## Colors

La galería usa un campo teal y un papel cálido con acentos terrosos; estos tokens describen el
índice y sus muestras, no las paletas propias de los sitios anfitriones.

### Primary

- **Campo teal** (`#193b43`, `--ground`): fondo de la galería y color de tinta principal (`--ink`).

### Secondary

- **Arcilla** (`#bd4a32`, `--clay`): acción principal y acento de subrayado en el foco de las
  muestras.
- **Salvia** (`#416258`, `--sage`): una de las superficies de muestra.

### Tertiary

- **Ocre** (`#d8c38b`, `--ochre`): acento de selección, foco de navegación y superficies de muestra.

### Neutral

- **Papel cálido** (`#f8f2e7`, `--stock`): texto principal y superficies claras de muestra.
- **Tinta atenuada** (`#38595d`, `--muted`): color secundario de texto.
- **Regla translúcida** (`rgb(248 242 231 / 28%)`, `--rule`): borde inferior de la navegación fija.

## Typography

**Display Font:** Bodoni Moda (con serif de reserva)

**Body Font:** Source Sans 3 (con sans-serif de reserva)

**Character:** El contraste entre la serif editorial de los títulos y la sans-serif funcional del
resto ayuda a distinguir la voz de la galería de las cinco identidades anfitrionas.

### Hierarchy

- **Display** (400, `clamp(3.2rem, 4vw, 3.75rem)`, line-height `0.96`, letter-spacing `-0.025em`):
  título principal; en pantallas de hasta `760px`, usa `clamp(3rem, 8vw, 4rem)`.
- **Title** (600, `1.125rem`, line-height `1.1`): nombre de cada muestra.
- **Body** (line-height `1.5`): texto de introducción y navegación en Source Sans 3.
- **Label** (`0.9rem`): categoría del sitio anfitrión en Source Sans 3.

## Layout

El contenido usa un ancho máximo de `1280px`; el contenedor deja `3rem` de margen total y se
estrecha en vistas móviles. La navegación permanece fija arriba con `72px` de alto. La sección usa
`120px` de espacio superior y `72px` inferior; a `1100px` o menos, ambos pasan a `96px` y `48px`. El
bloque de introducción usa una cuadrícula de 12 columnas con `24px` de separación.

La cuadrícula de muestras usa columnas adaptables con un mínimo de `13rem` y una separación de
`0.9rem`. En un escritorio amplio, las cinco tarjetas caben en una fila. A `1100px` o menos la
cuadrícula pasa a tres columnas; a `760px` o menos, a dos; a `480px` o menos, a una. En la
disposición de una columna, cada tarjeta pone el espécimen a la izquierda y el texto y enlace a la
derecha. Entre `761px` y `1100px`, una ventana de al menos `1101px` de alto usa una altura de
sección y una altura mínima de tarjeta de `300px`; con una ventana de hasta `1100px` de alto, la
sección duplica su altura y las tarjetas usan una altura mínima de `500px`.

## Elevation & Depth

Las tarjetas de la galería no usan sombras de elevación. El `box-shadow` de algunos especímenes solo
repite líneas gráficas; el color de cada muestra, su borde fino y el contraste con el fondo
establecen la separación. Al pasar el cursor o enfocar un enlace, la tarjeta sube `2px` y el borde
se vuelve más claro; con movimiento reducido se eliminan estas transiciones y el desplazamiento.

## Shapes

Las tarjetas tienen esquinas rectas y un borde de `1px`; no tienen radio ni sombra de elevación. Los
especímenes gráficos recortan sus formas dentro de su propia superficie y varían entre líneas,
círculos, planos geométricos y una trama de cuadrícula.

## Components

### Tarjetas de muestra

- **Forma:** tarjeta rectangular de esquinas rectas, con borde de `1px` y relleno de `0.8rem`.
- **Estructura:** espécimen gráfico arriba; categoría y título debajo; enlace subrayado en el pie.
  La tarjeta completa es un enlace a su página anfitriona.
- **Variación:** cada tarjeta tiene su combinación de superficie, tinta y tratamiento gráfico; el
  fragmento del sidecar muestra la variante Marea.
- **Hover / Focus:** eleva la tarjeta `2px`, aclara el borde y desplaza la flecha `3px`; el foco
  visible añade un contorno de `2px` con separación de `3px`, subraya el título y refuerza el
  subrayado del enlace.
- **Movimiento reducido:** sin transiciones ni desplazamiento.

## Do's and Don'ts

### Do

- **Do:** Limita esta paleta, Bodoni Moda y Source Sans 3 a la galería `demo/index.html`.
- **Do:** Mantén Marea, Shop, Portfolio, Studio y Fieldnotes como ejemplos estáticos con identidades
  propias.
- **Do:** Conserva el patrón de integración del widget como elemento común, no una paleta anfitriona
  compartida.
- **Do:** Mantén visibles los estados de foco y enlace, y ejecuta la animación de entrada solo
  cuando `prefers-reduced-motion: no-preference`.

### Don't

- **Don't:** Presentes este sistema como el lenguaje visual del dashboard o de la app propietaria.
- **Don't:** Apliques la paleta de la galería a los cinco sitios anfitriones ni borres sus
  diferencias.
- **Don't:** Añadas sombras de elevación a las tarjetas ni reproduzcas la animación de entrada
  cuando `prefers-reduced-motion: reduce`.
