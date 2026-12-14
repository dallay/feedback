<!-- markdownlint-disable MD041 -->
<div align="center">

# Feedback

**Recibe y organiza comentarios anónimos desde una bandeja privada para propietarios de sitios
web.**

[![Estado de CI](https://img.shields.io/github/actions/workflow/status/dallay/feedback/ci.yml?branch=main&label=CI)](https://github.com/dallay/feedback/actions/workflows/ci.yml)
[![Licencia MIT](https://img.shields.io/github/license/dallay/feedback)](LICENSE.md)

</div>
<!-- markdownlint-enable MD041 -->

Feedback permite instalar un widget por proyecto en sitios autorizados. Los visitantes envían
comentarios sin crear una cuenta y el propietario los revisa en un panel privado.

## Contenido

- [Funciones](#funciones)
- [Arquitectura](#arquitectura)
- [Inicio rápido](#inicio-rápido)
- [Instalar el widget](#instalar-el-widget)
- [Probar la demo](#probar-la-demo)
- [Respuestas por correo](#respuestas-por-correo)
- [Seguridad y límites](#seguridad-y-límites)
- [Desarrollo y pruebas](#desarrollo-y-pruebas)
- [Despliegue](#despliegue)
- [Documentación](#documentación)
- [Licencia](#licencia)

## Funciones

| Capacidad           | Descripción                                                                                           |
|---------------------|-------------------------------------------------------------------------------------------------------|
| Widget por proyecto | Recibe comentarios anónimos desde los orígenes web autorizados para cada proyecto.                    |
| Bandeja privada     | Organiza los comentarios por proyecto, categoría y estado.                                            |
| Categorías          | Clasifica los envíos como `Bug`, `Feature request`, `Question` o `Praise`.                            |
| Personalización     | Configura etiquetas en inglés y español, colores, posición y ancho del widget.                        |
| Respuestas manuales | Previsualiza y aprueba cada respuesta por correo desde el panel; no se envían respuestas automáticas. |
| Webhooks opcionales | Envía eventos firmados por proyecto sin incluir el texto del comentario ni el correo del visitante.   |

## Arquitectura

| Componente               | Tecnología                                                        |
|--------------------------|-------------------------------------------------------------------|
| Aplicación y API         | Rust con `laravel-rust`                                           |
| Panel del propietario    | Vue 3 e Inertia.js                                                |
| Base de datos de runtime | PostgreSQL                                                        |
| Widget                   | Script de carga e iframe servido por la aplicación                |
| Sitio de marketing       | Astro independiente en `landing/`; no lo sirve la aplicación Rust |

La aplicación y `landing/` son proyectos pnpm separados. Cada uno tiene su propio
`pnpm-workspace.yaml` y archivo de bloqueo. Instala las dependencias desde el directorio
correspondiente.

## Inicio rápido

### Requisitos

- Rust 1.99 o posterior.
- Node.js 24 y pnpm 12.26.0.
- PostgreSQL para ejecutar la aplicación.

### Preparar la aplicación

1. Copia `.env.example` a `.env` y configura `APP_URL`, `DB_CONNECTION=postgres` y `DATABASE_URL`
   para una base PostgreSQL disponible.
2. Genera la clave de la aplicación, ejecuta las migraciones y crea la primera cuenta de
   propietario:

   ```sh
   cargo run -- key:generate
   cargo run -- migrate
   cargo run -- owner:provision
   ```

   `owner:provision` solicita los datos de la cuenta y la contraseña. No hay registro público ni
   credenciales predeterminadas.

3. Instala las dependencias y arranca la aplicación, el worker de cola y Vite:

   ```sh
   corepack enable
   pnpm install --frozen-lockfile
   pnpm dev
   ```

## Instalar el widget

1. Inicia sesión y crea un proyecto.
2. Registra el origen exacto del sitio, incluido el esquema y el puerto si no es el predeterminado.
   No incluyas rutas, parámetros, comodines ni fragmentos.
3. Copia el fragmento generado para el proyecto y añádelo a la página del sitio:

   ```html
   <script src="https://feedback.example.com/feedback-loader.js" data-project-id="PROJECT_ID" async></script>
   ```

Para fijar el idioma, añade `data-locale="es"` o `data-locale="en"`. Si no hay una preferencia
válida, el widget usa el primer idioma compatible del navegador y recurre al inglés cuando no
encuentra uno.

## Probar la demo

Completa el [inicio rápido](#inicio-rápido) y mantén la aplicación en ejecución. Luego:

1. Ejecuta `pnpm run demo` desde la raíz del repositorio y usa la URL que imprime el servidor.
2. Añade ese origen exacto a los orígenes permitidos del proyecto. `localhost` y `127.0.0.1` son
   orígenes distintos.
3. En las páginas de `demo/`, sustituye `data-project-id="1"` por el ID de tu proyecto y configura
   el atributo `src` del script con el `APP_URL` de la aplicación.
4. Abre la demo en el navegador, envía un comentario de prueba y confirma que aparece en el panel.

No abras la demo con una URL `file://`: el navegador no la reconocerá como un origen HTTP permitido.

## Respuestas por correo

La configuración de ejemplo usa `MAIL_MAILER=log` y no envía correo a un proveedor externo. Para
usar Resend, configura estos valores en `.env`:

```dotenv
MAIL_MAILER=resend
RESEND_API_KEY=your-resend-api-key
MAIL_FROM_ADDRESS=feedback@example.com
MAIL_FROM_NAME="Feedback"
QUEUE_CONNECTION=database
```

El propietario debe previsualizar y enviar cada respuesta de forma explícita. Los envíos y cambios
de estado no generan correos automáticos. Mantén activo el worker de cola; `pnpm dev` lo inicia
junto con la aplicación. Si no se puede confirmar la aceptación del proveedor, la respuesta queda
marcada como fallida y no se reenvía automáticamente.

## Seguridad y límites

- El ID del proyecto es público y no es una credencial.
- La aplicación valida el origen exacto del navegador y limita la frecuencia de envío. Las
  comprobaciones de `Origin` no impiden que clientes que no son navegadores falsifiquen ese
  encabezado.
- No hay registro público ni una cuenta predeterminada. El propietario inicial se crea con
  `cargo run -- owner:provision`.
- Los webhooks incluyen metadatos del evento, identificadores, categoría y estados; no incluyen el
  texto del comentario, el correo del visitante ni el contexto de reproducción.

## Desarrollo y pruebas

Instala `just` por separado para usar las recetas del repositorio. `just --list` muestra la lista
completa.

El hook de pre-commit valida los archivos Markdown staged de la raíz, `docs/` y los `README.md`.
Para ejecutar el linter manualmente, usa `pnpm run lint:markdown`.

| Comando             | Acción                                                         |
|---------------------|----------------------------------------------------------------|
| `just dev`          | Inicia la aplicación, el worker de cola y Vite.                |
| `just test`         | Ejecuta las pruebas backend con SQLite y las pruebas frontend. |
| `just format-check` | Comprueba el formato de Rust.                                  |
| `just clippy`       | Ejecuta Clippy sin permitir advertencias.                      |
| `just types`        | Comprueba los tipos de Vue y TypeScript.                       |
| `just build`        | Construye el frontend de producción.                           |

GitHub Actions ejecuta CI en pull requests y en los cambios que llegan a `main`. El flujo comprueba
el backend, el frontend, el formato, los tipos y el build.

## Despliegue

Consulta la [guía de despliegue de producción](deploy/production/README.md) para el despliegue con
Dokploy, las imágenes de contenedor y los procedimientos operativos. La landing de Astro se
despliega por separado; consulta su [guía de la landing](landing/README.md).

## Documentación

- [Índice de ADRs](docs/adr/README.md): decisiones de arquitectura y sus estados.
- [Arquitectura hexagonal](docs/architecture/hexagonal-feedback.md): límites definidos para el
  piloto de entrega de respuestas.
- [Webhooks](docs/webhooks.md): eventos, firmas y controles de entrega.
- [Tenancy por workspace](docs/workspace-tenancy.md): propuesta de diseño; no confirma que el
  rollout esté completo en producción.
- [Guía de despliegue](deploy/production/README.md): despliegue y operación en producción.
- [Guía de la landing](landing/README.md): desarrollo y publicación del sitio Astro independiente.

## Licencia

Feedback se distribuye bajo la [licencia MIT](LICENSE.md).
