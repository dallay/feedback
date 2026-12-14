---
name: "Sample archive"
description: "Visual language of the widget integration gallery in demo/."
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

# Visual system: Sample archive

## Overview

**Creative North Star: “Sample archive”**

`DESIGN.md` describes only the `demo/index.html` gallery and its five static host pages under `demo/`. The teal field, warm paper, and clay, sage, and ochre accents frame the samples; Bodoni Moda gives character to the headings and Source Sans 3 keeps text and labels readable. This language belongs to the gallery: it does not define the visual system of the dashboard or the owner app.

Marea, Shop, Portfolio, Studio, and Fieldnotes keep their own visual identities; their palettes, typography, and compositions are not unified with the index's. What they share is the widget integration pattern and their presentation as static example pages. Gallery interaction is communicated with links, underlines, and visible focus; the entrance animation runs only with `prefers-reduced-motion: no-preference`.

**Key Characteristics:**

- The index gathers five host contexts to compare how the widget fits in.
- On wide desktops, the five samples occupy one row; on mobile, the list becomes one column.
- The gallery palette and typography are not applied as a common system to the five hosts.
- Focus and links indicate interaction; the animation respects the reduced-motion preference.

## Colors

The gallery uses a teal field and warm paper with earthy accents; these tokens describe the index and its samples, not the host sites' own palettes.

### Primary

- **Teal field** (`#193b43`, `--ground`): gallery background and main ink color (`--ink`).

### Secondary

- **Clay** (`#bd4a32`, `--clay`): primary action and underline accent on sample focus.
- **Sage** (`#416258`, `--sage`): one of the sample surfaces.

### Tertiary

- **Ochre** (`#d8c38b`, `--ochre`): selection accent, navigation focus, and sample surfaces.

### Neutral

- **Warm paper** (`#f8f2e7`, `--stock`): main text and light sample surfaces.
- **Muted ink** (`#38595d`, `--muted`): secondary text color.
- **Translucent rule** (`rgb(248 242 231 / 28%)`, `--rule`): bottom border of the fixed navigation.

## Typography

**Display Font:** Bodoni Moda (with serif fallback)

**Body Font:** Source Sans 3 (with sans-serif fallback)

**Character:** The contrast between the editorial serif of the headings and the functional sans-serif of the rest helps distinguish the gallery's voice from the five host identities.

### Hierarchy

- **Display** (400, `clamp(3.2rem, 4vw, 3.75rem)`, line-height `0.96`, letter-spacing `-0.025em`): main heading; on screens up to `760px`, uses `clamp(3rem, 8vw, 4rem)`.
- **Title** (600, `1.125rem`, line-height `1.1`): name of each sample.
- **Body** (line-height `1.5`): introductory text and navigation in Source Sans 3.
- **Label** (`0.9rem`): host site category in Source Sans 3.

## Layout

The content uses a maximum width of `1280px`; the container leaves `3rem` of total margin and narrows on mobile views. The navigation stays fixed at the top with a height of `72px`. The section uses `120px` of top space and `72px` at the bottom; at `1100px` or less, both become `96px` and `48px`. The introductory block uses a 12-column grid with `24px` gaps.

The sample grid uses adaptable columns with a minimum of `13rem` and a `0.9rem` gap. On a wide desktop, the five cards fit in one row. At `1100px` or less the grid becomes three columns; at `760px` or less, two; at `480px` or less, one. In the one-column layout, each card puts the specimen on the left and the text and link on the right. Between `761px` and `1100px`, a viewport at least `1101px` tall uses a section height and a minimum card height of `300px`; with a viewport up to `1100px` tall, the section doubles its height and the cards use a minimum height of `500px`.

## Elevation & Depth

Gallery cards do not use elevation shadows. The `box-shadow` on some specimens only repeats graphic lines; each sample's color, its thin border, and the contrast with the background establish the separation. On hover or link focus, the card rises `2px` and the border lightens; with reduced motion these transitions and the displacement are removed.

## Shapes

Cards have square corners and a `1px` border; they have no radius or elevation shadow. Graphic specimens clip their shapes within their own surface and vary between lines, circles, geometric planes, and a grid pattern.

## Components

### Sample cards

- **Shape:** rectangular card with square corners, a `1px` border, and `0.8rem` padding.
- **Structure:** graphic specimen on top; category and title below; underlined link in the footer. The whole card is a link to its host page.
- **Variation:** each card has its own combination of surface, ink, and graphic treatment; the sidecar snippet shows the Marea variant.
- **Hover / Focus:** raises the card `2px`, lightens the border, and moves the arrow `3px`; visible focus adds a `2px` outline with `3px` offset, underlines the title, and strengthens the link underline.
- **Reduced motion:** no transitions or displacement.

## Do's and Don'ts

### Do:

- **Do:** Limit this palette, Bodoni Moda, and Source Sans 3 to the `demo/index.html` gallery.
- **Do:** Keep Marea, Shop, Portfolio, Studio, and Fieldnotes as static examples with their own identities.
- **Do:** Keep the widget integration pattern as the common element, not a shared host palette.
- **Do:** Keep focus and link states visible, and run the entrance animation only when `prefers-reduced-motion: no-preference`.

### Don't:

- **Don't:** Present this system as the visual language of the dashboard or the owner app.
- **Don't:** Apply the gallery palette to the five host sites or erase their differences.
- **Don't:** Add elevation shadows to the cards or replay the entrance animation when `prefers-reduced-motion: reduce`.
