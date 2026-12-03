# ThefReportes

**Aplicación de escritorio con datos locales para convertir exportaciones CSV de un CRM en reportes comerciales en Excel o PDF.**

[![Licencia: MIT](https://img.shields.io/badge/licencia-MIT-2ea44f.svg)](LICENSE)
[![Tauri 2](https://img.shields.io/badge/Tauri-2.x-24C8DB?logo=tauri&logoColor=white)](https://tauri.app)
[![React 19](https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=black)](https://react.dev)
[![Rust](https://img.shields.io/badge/Rust-1.94-000000?logo=rust&logoColor=white)](https://www.rust-lang.org)

> **Estado:** MVP funcional. Se aceptan forks, reportes de errores y contribuciones.

thef Reportes nace para eliminar la limpieza manual de exportaciones de CRM. La aplicación importa uno o varios CSV, aplica reglas de limpieza en memoria, calcula métricas comerciales y genera un libro XLSX completo o un PDF ejecutivo. Todo ocurre en la computadora del usuario: no hay servidor, API remota ni telemetría.

La aplicación de escritorio vive en [`thef-reporter/`](thef-reporter/). Consulta su [README técnico](thef-reporter/README.md) para detalles de desarrollo y compilación.

## Características

- **Importación flexible:** selecciona archivos con el diálogo nativo o arrástralos sobre la ventana.
- **Flujo automático:** un CSV genera un reporte individual; dos o más se procesan como lote con un reporte independiente por archivo.
- **Limpieza reversible:** filtra fechas, excluye filas vacías o inválidas, elimina duplicados y aplica reglas por estatus sin modificar el CSV original.
- **Categorías personalizables:** estatus, prioridad, origen y medio con etiquetas, colores y marca de venta realizada.
- **Reportes XLSX:** resumen, análisis comercial, seguimiento y datos RAW con tablas, filtros y gráficas; incluye filtro dinámico por responsable sin macros.
- **Guía integrada:** una hoja **Guía de lectura** y un glosario en el PDF explican qué significan los indicadores, las conversiones, los valores válidos, vacíos e inválidos, y las categorías «Sin dato» y «Sin catalogar».
- **PDF ejecutivo:** KPIs, gráficas vectoriales, comparativo por responsable y detalle completo por persona, sin filas RAW ni datos de contacto.
- **Biblioteca local:** registra los CSV procesados y los reportes generados, conserva alias y permite abrir archivos o revincular fuentes movidas.
- **Apertura directa:** abre el reporte generado o muestra su carpeta desde la aplicación.
- **Actualizaciones integradas:** comprueba si hay una versión nueva, muestra un aviso global, descarga e instala paquetes firmados y permite reiniciar desde la interfaz. La comprobación automática se puede desactivar.
- **Experiencia local:** tema claro/oscuro, vista previa paginada, textos en español de México y datos 100 % locales; solo la comprobación de actualizaciones usa Internet.

## Stack

| Capa | Tecnología |
| --- | --- |
| Interfaz | React 19, TypeScript, Vite, Tailwind CSS, shadcn/ui y lucide-react |
| Escritorio | Tauri v2 |
| Núcleo | Rust, rusqlite, csv, chrono, rust_xlsxwriter y printpdf |
| Pruebas | Vitest + React Testing Library; `cargo test` + `tempfile` |
| Persistencia | SQLite embebido |

## Requisitos

- **Node.js** 22 o superior y **pnpm**.
- **Rust** 1.94 o superior.
- Dependencias de Tauri v2 para el sistema operativo: WebKitGTK en Linux, WebView2 en Windows o WebKit en macOS. Consulta los [requisitos de Tauri](https://v2.tauri.app/start/prerequisites/).

## Inicio rápido

```bash
# Desde la raíz del repositorio
cd thef-report-formatter
pnpm install

# Aplicación de escritorio en modo desarrollo
pnpm tauri dev
```

Para trabajar solo con la interfaz en el navegador:

```bash
pnpm dev
```

La interfaz web no tiene acceso a los comandos locales de Tauri; usa `pnpm tauri dev` para probar importación, SQLite y generación de reportes.

## Comandos

| Comando | Descripción |
| --- | --- |
| `pnpm dev` | Servidor de desarrollo del frontend |
| `pnpm tauri dev` | Aplicación de escritorio en modo desarrollo |
| `pnpm test` | Pruebas de componentes y lógica del frontend |
| `pnpm lint` | Análisis estático con Oxlint |
| `pnpm build` | Compilación de producción del frontend |
| `cargo test --manifest-path src-tauri/Cargo.toml` | Pruebas de dominio, CSV, SQLite y reportes |
| `cargo fmt --manifest-path src-tauri/Cargo.toml --check` | Verificación de formato Rust |
| `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings` | Análisis estático de Rust |
| `pnpm tauri build` | Compilación de la aplicación y sus instaladores |
| `pnpm build:release` | Compilación firmada con artefactos de actualización (requiere la llave privada) |

Los artefactos de escritorio se generan en `thef-reporter/src-tauri/target/release/bundle/` (DEB, RPM y AppImage en Linux; MSI/NSIS en Windows; DMG/app en macOS).

## Estructura del repositorio

```text
.
├── thef-reporter/                 Aplicación Tauri + React
│   ├── src/                       Interfaz, componentes y lógica de presentación
│   ├── src-tauri/                 Comandos Tauri, dominio Rust e infraestructura
│   ├── README.md                  Guía técnica de la aplicación
│   └── package.json
├── LICENSE                        Licencia MIT
├── PLAN_DE_FASES.md               Plan de implementación y verificación
└── README.md                      Este documento
```

La UI no calcula métricas comerciales ni accede a rutas arbitrarias: los comandos Tauri validan la entrada y delegan en los servicios de dominio e infraestructura.

## Privacidad y datos locales

- **No hay backend, API remota ni telemetría.** Todo el procesamiento de CSV y reportes ocurre sin conexión a Internet.
- **Única función en línea:** la comprobación de actualizaciones consulta el manifiesto público de GitHub Releases y, si el usuario lo acepta, descarga el paquete firmado. No se envían CSV, reportes, rutas ni datos de contacto.
- La base SQLite se guarda en el directorio de datos administrado por Tauri.
- SQLite contiene preferencias, categorías comerciales y metadatos de la biblioteca; **no** almacena los CSV completos.
- Los archivos CSV originales nunca se modifican: la limpieza se aplica en memoria.
- Los reportes se escriben únicamente en la carpeta de exportación elegida por el usuario.
- Los datos de contacto del CSV se conservan en la hoja RAW del XLSX y se excluyen del PDF ejecutivo.

## Plataformas

El MVP se compiló y verificó en Linux con bundles DEB, RPM y AppImage. Tauri v2 permite compilar en Windows y macOS, pero los instaladores deben generarse en cada sistema operativo. No se distribuyen binarios precompilados en este repositorio.

## Contribuir

1. Haz un fork del repositorio.
2. Crea una rama descriptiva para tu cambio.
3. Implementa la mejora o corrección y añade pruebas cuando corresponda.
4. Ejecuta las verificaciones antes de abrir el pull request:

   ```bash
   cd thef-report-formatter
   pnpm lint
   pnpm test
   pnpm build
   cargo fmt --manifest-path src-tauri/Cargo.toml --check
   cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
   cargo test --manifest-path src-tauri/Cargo.toml
   ```

5. Abre un pull request explicando el problema, la solución y las pruebas realizadas.

Convenciones del proyecto:

- El código, los identificadores, los modelos y las pruebas se escriben en **inglés**.
- La interfaz, los reportes y los textos de usuario se escriben en **español de México (`es-MX`)**.
- No incluyas CSV reales, bases de datos locales, reportes generados ni datos personales en los commits.
- Para cambios grandes, abre primero un issue para discutir el enfoque.

## Licencia

Este proyecto se distribuye bajo la **licencia MIT**. Consulta el archivo [LICENSE](LICENSE).

Puedes usar, copiar, modificar, fusionar, publicar, distribuir, sublicenciar y vender copias del software, incluso con fines comerciales, siempre que conserves el aviso de copyright y el texto de la licencia. El software se entrega **“tal cual”**, sin garantías de ningún tipo.

---

<sub>Proyecto original creado y mantenido por <a href="https://github.com/TheFunadou">thefunadou</a>.</sub>
