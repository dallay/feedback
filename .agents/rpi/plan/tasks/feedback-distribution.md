# Distribución de Margindrop

Ruta: **Direct inline**

Estado: **Checking**

Diseño aprobado: `tmp/plans/2026-12-12-margindrop-distribution-design.md`

## Objetivo

Preparar una imagen OCI de producción y un proceso de release que publique versiones públicas en
GHCR y Docker Hub. El despliegue en Dokploy, la ejecución del piloto y las publicaciones Cargo/npm
quedan fuera de esta entrega.

## Cortes de trabajo

### RPI-001 — Imagen OCI de producción

**Resultado:** el operador puede construir y verificar localmente la imagen de Margindrop.

**Criterios de aceptación:**

- La imagen incluye el binario Rust y los assets Vue de producción.
- El runtime usa un usuario no-root y no incorpora secretos conocidos en la imagen.
- El contenedor inicia y responde correctamente en `/up` y `/login`.
- La CI construye y ejecuta el smoke test de la imagen `linux/amd64` en cada PR y push a `main`.
- La construcción y el smoke test tienen comandos reproducibles y evidencia real.

**Evidencia local:** Docker/Buildx no permitió construir la imagen en esta máquina; la construcción
y el smoke test sí pasaron en CI para `linux/amd64`.

- `bash -n scripts/container-smoke.sh` terminó con código 0; solo valida sintaxis, no ejecución.
-
`docker build --tag feedback:junie-rpi001-20261212 --build-arg BUILD_VERSION=local --build-arg BUILD_REVISION=working-tree .`
excedió 1200 segundos; no se produjo la imagen con ese tag.
- `bash scripts/container-smoke.sh feedback:local` excedió 120 segundos. La traza se detuvo en
  `docker run --rm --entrypoint /bin/sh`; no llegó a iniciar el servidor ni a consultar `/up`.
- `docker buildx ls` reportó el builder `dory` con `DeadlineExceeded`; los builders de OrbStack
  apuntan a sockets inexistentes.
- La imagen preexistente `feedback:local` se creó antes de este trabajo y no se usa como evidencia.
  La búsqueda de contenedores `feedback-smoke` no encontró contenedores temporales.

### RPI-002 — Release y publicación multi-registro

**Resultado:** el repositorio queda configurado para que un release versionado aprobado publique la
misma imagen multiarch en GHCR y Docker Hub, después de superar los controles.

**Criterios de aceptación:**

- `release-please` mantiene la versión y genera el release desde un tag `vX.Y.Z`.
- Release Please se ejecuta tras un `CI` exitoso de `push` a `main`; la publicación exige que el SHA
  etiquetado coincida con el SHA verificado por esa CI.
- La imagen se publica solo después del evento `release.published`; la actualización serializada de
  `latest` vuelve a buscar la versión estable más alta con imágenes del mismo digest en ambos
  registros.
- La publicación depende de la validación de la imagen y de `RELEASE_PUBLICATION_ENABLED == 'true'`;
  la variable no se activa en este cambio.
- La imagen `linux/amd64` y `linux/arm64` recibe tags semánticos y `latest` en ambos registros
  públicos.
- El resumen comprueba por separado los tags versionados y `latest` de GHCR y Docker Hub y muestra
  fallos parciales.
- La configuración no publica en Cargo ni npm.
- Las credenciales se obtienen de secretos de GitHub Actions; no se ejecuta una publicación real
  durante el trabajo local.

**Requisitos externos:** configurar `APP_ID`, `APP_PRIVATE_KEY`, `DOCKERHUB_USERNAME` y
`DOCKERHUB_TOKEN`; confirmar que el namespace de Docker Hub existe; activar
`RELEASE_PUBLICATION_ENABLED` solo después de validar la configuración y hacer pública la imagen de
GHCR tras su primera publicación, si hace falta.

**Evidencia:** validaciones estáticas y CI de contenedor pasadas; publicación externa pendiente.

-
`actionlint .github/workflows/ci.yml .github/workflows/release.yml .github/workflows/release-please.yml`,
`shellcheck -S warning scripts/container-smoke.sh`, `bash -n scripts/container-smoke.sh`, el parseo
YAML con Ruby y el parseo JSON con Node terminaron correctamente.
- La ejecución `48971147403` de la PR #31 construyó la imagen y el smoke registró:
  `GET /up and /login returned HTTP 200`.
- `gh pr checks 31 --repo dallay/feedback --watch` confirmó que todos los checks remotos pasaron,
  incluido SonarCloud. CodeRabbit quedó omitido.
- `gh workflow list --repo dallay/feedback` no muestra `Release`: el workflow y los demás cambios
  siguen sin integrarse en GitHub.
- `gh release list` no encontró releases existentes; las listas de secretos y variables a nivel del
  repositorio están vacías.
- No se creó un release ni se publicó una imagen; la ejecución requiere integrar el workflow,
  configurar los secretos, activar `RELEASE_PUBLICATION_ENABLED=true` y publicar un release.

## Evidencia inicial

- `Cargo.toml` define `feedback` como aplicación con `publish = false`; `package.json` es privado.
- La CI existente ya ejecuta pruebas Rust con PostgreSQL, pruebas frontend y un smoke test E2E
  sintético.
- No existe `Dockerfile` ni workflow de publicación de contenedores en este repositorio.
- El checkout ya contenía elementos sin seguimiento en `.taste-skill/`, `demo/.taste-skill/` y
  `tmp/`; se preservarán sin cambios.
- El usuario aprobó la distribución pública en GHCR y Docker Hub, sin artefactos Cargo/npm.

## Progreso

- Diseño revisado y aprobado.
- `RPI-001` está validado en CI para `linux/amd64`; la construcción local y la publicación multiarch
  siguen sin verificarse.
- `RPI-002` está implementado en la PR #31; SonarCloud pasó después de separar Release Please del
  workflow de publicación. La publicación todavía no se ha probado.
- No se ha ejecutado ningún release ni publicación de imagen.
- No hay secretos ni variables a nivel del repositorio y no existen releases publicados.
- Próximo paso: revisar e integrar la PR #31; después, configurar secretos y variable, ejecutar el
  primer release y verificar la imagen publicada. La construcción local sigue bloqueada por
  Docker/Buildx; Compose/Dokploy y el piloto real quedan pendientes.