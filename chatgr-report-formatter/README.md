# ChatGR Reportes

> Documentación general, licencia y guía de contribución: [README principal](../README.md).

Aplicación de escritorio **offline** para convertir exportaciones CSV de un CRM en reportes comerciales listos para usar. Todo el procesamiento, la persistencia y la generación de archivos ocurren en la computadora del usuario: no hay servidor, API remota ni telemetría.

## Funciones principales

- Importa uno o varios CSV mediante el diálogo nativo o arrastrándolos sobre la ventana.
- Procesa un archivo con el flujo individual y varios archivos como lote, generando un reporte independiente por CSV.
- Limpia datos en memoria (fechas, duplicados, vacíos y estatus) sin modificar los archivos originales.
- Genera libros **XLSX** completos o **PDF ejecutivos** sin filas RAW ni datos de contacto.
- Usa categorías configurables de estatus, prioridad, origen y medio, con colores y marca de conversión.
- Registra los CSV procesados en una biblioteca local para volver a abrirlos o revincularlos.
- Permite abrir el reporte generado o mostrarlo en su carpeta desde la propia aplicación.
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

## Datos locales

- La base SQLite se guarda en el directorio de datos de la aplicación administrado por Tauri.
- Contiene preferencias, categorías comerciales y metadatos de los CSV de la biblioteca.
- **No** almacena los CSV completos ni copia los archivos originales.
- Los reportes se escriben en la carpeta de exportación configurada por el usuario.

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
