# thef Reportes

> Documentación general, licencia y guía de contribución: [README principal](../README.md).

Aplicación de escritorio **offline** para convertir exportaciones CSV de un CRM en reportes comerciales listos para usar. Todo el procesamiento, la persistencia y la generación de archivos ocurren en la computadora del usuario: no hay servidor, API remota ni telemetría.

## Funciones principales

- Importa uno o varios CSV mediante el diálogo nativo o arrastrándolos sobre la ventana.
- Procesa un archivo con el flujo individual y varios archivos como lote, generando un reporte independiente por CSV.
- Limpia datos en memoria (fechas, duplicados, vacíos y estatus) sin modificar los archivos originales.
- Genera libros **XLSX** completos o **PDF ejecutivos** sin filas RAW ni datos de contacto.
- Permite escribir un **título opcional** para el reporte; si se deja vacío se usa «Reporte comercial». El mismo título se aplica a todos los archivos de un lote.
- Usa categorías configurables de estatus, prioridad, origen y medio, con colores y marca de venta realizada.
- Registra los CSV procesados y los reportes generados en una biblioteca local con pestañas, búsqueda, apertura directa y revinculación de archivos movidos.
- Permite abrir cada reporte generado o mostrarlo en su carpeta desde la propia aplicación.
- Incluye un filtro por responsable en **Resumen** y **Análisis comercial** del XLSX que recalcula tablas, indicadores y gráficas sin macros.
- Añade al PDF ejecutivo el comparativo por responsable y bloques completos de estatus, prioridad, producto, origen, medio y **Valor de cotización**.
- Explica cada indicador en la hoja **Guía de lectura** del XLSX y en el **Glosario de indicadores** del PDF, incluidos los valores con valor y sin valor del **Valor de cotización** y el grupo **Sin producto asignado**.
- Comprueba si hay actualizaciones publicadas en GitHub Releases y permite instalarlas desde la app cuando el paquete lo admite.

### Filtro por responsable en el XLSX

La hoja **Resumen** incluye una lista desplegable con `Todos` y cada responsable detectado. Al elegir una persona, las tablas, los indicadores y las gráficas de **Resumen** y **Análisis comercial** se recalculan con fórmulas nativas de Excel. El archivo no contiene macros: las categorías de las gráficas permanecen fijas y las que no tienen registros para el responsable seleccionado se muestran en cero.

El PDF no se filtra: siempre es el reporte ejecutivo completo e incluye un bloque detallado por responsable.
- Ofrece tema claro/oscuro, vista previa paginada y textos en español de México.

## Requisitos de desarrollo

- Node.js 22 o superior y **pnpm**.
- Rust 1.90 o superior.
- Dependencias de Tauri v2 para el sistema operativo (WebKitGTK en Linux, WebView2 en Windows, WebKit en macOS).

## Comandos

```bash
# Instalar dependencias del frontend
pnpm install

# Desarrollo solo del frontend en el navegador
pnpm dev

# Aplicación de escritorio en modo desarrollo
pnpm tauri dev

# Pruebas y verificaciones
pnpm test
pnpm lint
pnpm build
cargo test --manifest-path src-tauri/Cargo.toml
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings

# Compilar la aplicación de escritorio y sus instaladores
pnpm tauri build
```

Los artefactos de compilación se generan en `src-tauri/target/release/bundle/` según el sistema operativo (deb/rpm/AppImage en Linux, MSI/NSIS en Windows, DMG/app en macOS).

## Actualizaciones

La app consulta `https://github.com/TheFunadou/thef-report-formatter/releases/latest/download/latest.json` al iniciar y también desde **Actualizaciones** en la barra lateral. La comprobación se puede desactivar en esa misma pantalla. Internet solo se usa para buscar y descargar actualizaciones; los CSV, la configuración y los reportes permanecen locales.

Antes de instalar, la app verifica la firma digital del paquete con la clave pública incluida en `src-tauri/tauri.conf.json`. Los paquetes sin firma válida se rechazan.

- **Linux:** la instalación automática solo está disponible para el paquete **AppImage**. Las versiones `.deb` y `.rpm` deben descargarse y actualizarse manualmente desde la página de lanzamientos.
- **Windows:** se admiten los instaladores NSIS y MSI; el modo de instalación es pasivo.
- **Desarrollo:** las compilaciones de desarrollo pueden comprobar si existe una versión nueva, pero nunca instalan sobre el árbol de trabajo.
- **macOS:** el flujo de publicación actual compila Linux y Windows. Si se añade macOS a la matriz del workflow, requiere su propio paquete y firma.

### Publicar una versión

1. Actualiza la versión en `package.json`, `src-tauri/Cargo.toml` y `src-tauri/tauri.conf.json`. Ejecuta `cargo check` para actualizar `Cargo.lock`.
2. Crea y sube una etiqueta `v*` (por ejemplo, `v1.1.1`). El workflow [`.github/workflows/release.yml`](../.github/workflows/release.yml) compila Linux y Windows, firma los artefactos y crea un borrador de release con `latest.json`.
3. Revisa el borrador, publica la release y confirma que no está marcada como *prerelease*. El endpoint `releases/latest` solo resuelve releases publicadas y no preliminares.
4. Para probar una actualización real, publica primero una versión instalable (por ejemplo, `v1.1.0`) y después una versión superior (por ejemplo, `v1.1.1`) desde una instalación anterior.

La primera versión con soporte de actualizaciones es **v1.1.0**. Una versión anterior no puede actualizarse a sí misma porque no incluye el complemento.

### Secretos de firma

El workflow necesita estos secretos del repositorio:

- `TAURI_SIGNING_PRIVATE_KEY`: contenido de la clave privada de firma.
- `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`: contraseña de la clave, si se configuró al generarla.

Para generar un par de claves nuevo:

```bash
pnpm tauri signer generate -w ~/.tauri/thef-report-formatter.key
```

Guarda la clave privada fuera del repositorio y nunca la confirmes en Git. La clave pública que imprime el comando debe coincidir con `plugins.updater.pubkey` en `src-tauri/tauri.conf.json`; si cambias de clave, actualiza ese valor y vuelve a publicar una versión instalable.

## Datos locales

- La base SQLite se guarda en el directorio de datos de la aplicación administrado por Tauri.
- Contiene preferencias, categorías comerciales y metadatos de los CSV y reportes de la biblioteca.
- **No** almacena los CSV completos ni copia los archivos originales.
- Los reportes se escriben en la carpeta de exportación configurada por el usuario; la biblioteca solo guarda su referencia.

## Arquitectura

```text
src/                      Interfaz React + TypeScript + Vite
  components/             Layout, sidebar y componentes base
  features/               Onboarding, inicio, biblioteca, limpieza, exportación y configuración
  lib/tauri.ts            Contratos tipados y mocks de pruebas para los comandos Tauri
src-tauri/src/
  commands/               Comandos Tauri (validación y coordinación)
  domain/                 Modelos, limpieza, normalización, métricas y reglas de reporte
  infrastructure/         CSV, SQLite, sistema de archivos, XLSX y PDF
```

La UI no calcula métricas comerciales ni accede a rutas arbitrarias: los comandos Tauri validan la entrada y delegan en los servicios de dominio e infraestructura.

## Licencia

Este proyecto se distribuye bajo la **licencia MIT**. Consulta el archivo [LICENSE](../LICENSE).

---

<sub>Proyecto original creado y mantenido por <a href="https://github.com/TheFunadou">thefunadou</a>.</sub>
