# Plan de Implementación por Fases y Checklist de Steps

Este documento registra el progreso del proyecto paso a paso, manteniendo actualizado el estado de cada fase y subtarea de acuerdo con las especificaciones de `AGENTS.md`.

---

## Fase 1 — Inicialización y Entorno Base
**Objetivo:** App base configurada que abre en escritorio, con soporte de estilos y suite de pruebas frontend y backend.

- [x] **Paso 1.1:** Crear proyecto Tauri v2 (`src-tauri` generado e integrado).
- [x] **Paso 1.2:** Configurar React 19, TypeScript y Vite.
- [x] **Paso 1.3:** Configurar gestor de paquetes pnpm.
- [x] **Paso 1.4:** Configurar Tailwind CSS y utilidades base (`clsx`, `tailwind-merge`, helper `cn()`).
- [x] **Paso 1.5:** Instalar `lucide-react` para iconografía estándar.
- [x] **Paso 1.6:** Instalar y configurar Vitest, React Testing Library y jsdom para pruebas de UI (`vitest.config.ts`, `setup.ts`, `tauri.ts`).
- [x] **Paso 1.7:** Crear prueba unitaria frontend de prueba y verificar `pnpm test` y `pnpm build`.
- [x] **Paso 1.8:** Verificar compilación inicial de Rust / Tauri con `cargo check`.

---

## Fase 2 — Layout, Navegación y Asistente Inicial (Onboarding Wizard)
**Objetivo:** Interfaz estructurada (sidebar + contenido) y asistente por pasos para el primer arranque.

- [x] **Paso 2.1:** Implementar layout con Sidebar lateral colapsable y área de contenido principal (`AppSidebar`, `AppLayout`).
- [x] **Paso 2.2:** Configurar secciones de navegación: Inicio, Archivos y Configuración con iconos `lucide-react`.
- [x] **Paso 2.3:** Crear estructura del Asistente Inicial (Onboarding Wizard) en formato de pasos (`steps`).
  - [x] Paso 1: Carpeta predeterminada de salida (`StepExportFolder.tsx`).
  - [x] Paso 2: Estatus comerciales y marca de conversión (`StepDimensionEditor.tsx`).
  - [x] Paso 3: Niveles de prioridad (`StepDimensionEditor.tsx`).
  - [x] Paso 4: Plataformas de origen (`StepDimensionEditor.tsx`).
  - [x] Paso 5: Medios de captación (`StepDimensionEditor.tsx`).
  - [x] Paso 6: Resumen y confirmación (`StepSummary.tsx`).
- [x] **Paso 2.4:** Crear pantalla de Inicio con estados vacíos (`HomeScreen.tsx`).
- [x] **Paso 2.5:** Añadir pruebas de renderizado y navegación con Vitest (`AppSidebar.test.tsx`, `OnboardingWizard.test.tsx`, `App.test.tsx` — 9 tests aprobados).

---

## Fase 3 — Persistencia de Configuración, Ruta y Dimensiones
**Objetivo:** Configuración de carpeta y personalización CRUD de dimensiones comerciales persistidas en SQLite.

- [x] **Paso 3.1:** Crear migraciones SQLite para `app_settings` y `dimension_categories` con valores predeterminados (seeds).
- [x] **Paso 3.2:** Implementar comandos Tauri en Rust para leer/guardar configuración (`settings.rs`) y categorías (`dimensions.rs`).
- [x] **Paso 3.3:** Implementar selector nativo de carpeta y sugerencia de ruta predeterminada del sistema (`tauri-plugin-dialog`, `get_suggested_export_folder`).
- [x] **Paso 3.4:** Crear pantalla de Configuración en UI (cambio de ruta y pestañas CRUD para estatus, prioridad, origen, medio).
- [x] **Paso 3.5:** Conectar el Onboarding Wizard con los comandos Tauri de persistencia.
- [x] **Paso 3.6:** Visualizar carpeta activa en pantalla de Inicio y campo de nombre XLSX.
- [x] **Paso 3.7:** Pruebas unitarias de comandos Rust (`cargo test`: 3 tests aprobados) y componentes de configuración (`vitest`: 10 tests aprobados).

---

## Fase 4 — Importación de CSV y Procesamiento Automático
**Objetivo:** Carga de uno o varios archivos por drag-and-drop nativo o diálogo, procesando según la cantidad seleccionada.

- [x] **Paso 4.1:** Implementar diálogo nativo de selección de archivos `.csv` (`pickCsvFilesDialog` con filtro `.csv`).
- [x] **Paso 4.2:** Implementar zona de Drag-and-Drop con el evento nativo de Tauri v2 (`getCurrentWebview().onDragDropEvent`) y fallback HTML5 para navegador.
- [x] **Paso 4.3:** Validar formato `.csv`, existencia, permisos y legibilidad (`validate_csv_file` en Rust, 4 tests aprobados).
- [x] **Paso 4.4:** Eliminar el selector Individual/Múltiple: 1 archivo usa el flujo individual y 2+ archivos usan el lote automáticamente.
- [x] **Paso 4.5:** Lista de archivos seleccionados con tamaño formateado, ruta y acción para quitarlos individualmente o todos.
- [x] **Paso 4.6:** Validación de selección múltiple sin diálogos de resolución; cada archivo conserva sus reglas y se informa el flujo activo.
- [x] **Paso 4.7:** Pruebas automatizadas de selección, drag-and-drop nativo y flujos por cantidad (`HomeScreen.test.tsx`).

---

## Fase 5 — Lectura, Detección y Vista Previa de CSV
**Objetivo:** Lectura robusta de CSV en Rust sin alterar archivos originales.

- [x] **Paso 5.1:** Implementar lector CSV en Rust (`csv` crate en `src-tauri/src/infrastructure/csv_reader.rs`).
- [x] **Paso 5.2:** Detección automática de delimitador (coma, punto y coma, tabulador, barra) y manejo de UTF-8 con despojo de BOM.
- [x] **Paso 5.3:** Lectura de encabezados y preservación de identificadores/teléfonos como texto sin pérdida de ceros ni formato.
- [x] **Paso 5.4:** Vista previa con muestra acotada a 1000 filas, selector de delimitador y paginación de 10 (predeterminado), 15, 20, 30, 50, 100 o todos (`CsvPreviewModal.tsx`).
- [x] **Paso 5.5:** Manejo y reporte de advertencias/errores de codificación y filas irregulares.
- [x] **Paso 5.6:** Pruebas Rust con archivos temporales y casos límite (11 tests aprobados en `cargo test`, 20 tests en Vitest).

---

## Fase 6 — Catálogo de Archivos Fuente en SQLite
**Objetivo:** Biblioteca opcional de fuentes con metadatos y revinculación.

- [x] **Paso 6.1:** Crear tabla `source_files` en SQLite (esquema inicializado en `database.rs`).
- [x] **Paso 6.2:** Comandos Tauri para alta, listado, filtrado y edición de alias (`register_source_file`, `list_source_files`, `update_source_alias`).
- [x] **Paso 6.3:** Detección de fuentes movidas o inaccesibles con badge "Archivo no encontrado" (`is_available` dinámico).
- [x] **Paso 6.4:** Flujo de revinculación ("Localizar archivo" con `relink_source_file`).
- [x] **Paso 6.5:** Eliminación de referencias individuales o vaciado de catálogo sin borrar archivos físicos.
- [x] **Paso 6.6:** Pruebas unitarias de base de datos y comandos (`test_source_files_lifecycle` en Rust, `LibraryScreen.test.tsx` con 5 tests en Vitest).

---

## Fase 7 — Limpieza Configurable en Memoria
**Objetivo:** Reglas reversibles de filtrado y saneamiento de datos previo a la exportación.

- [x] **Paso 7.1:** Modelo de reglas de limpieza en Rust.
- [x] **Paso 7.2:** Filtro por rango de fechas según columna elegida.
- [x] **Paso 7.3:** Detección y eliminación de duplicados por columnas seleccionadas.
- [x] **Paso 7.4:** Exclusión de filas vacías o por condición de estatus.
- [x] **Paso 7.5:** Normalización de espacios y vacíos.
- [x] **Paso 7.6:** UI para configurar limpieza y visualizar registros conservados/excluidos.
- [x] **Paso 7.7:** Pruebas unitarias de cada regla de limpieza.

**Verificación:** 26 pruebas de dominio Rust aprobadas al cerrar la fase; `rustfmt` y `clippy` sin advertencias en el dominio; 34 pruebas frontend aprobadas y `pnpm build` correcto. La app completa compila con WebKitGTK y la suite se amplió en fases posteriores. La limpieza inicia desactivada, el modal ofrece la configuración recomendada y todas las reglas se aplican en memoria sin modificar el CSV.

---

## Fase 8 — Motor de Métricas y Normalización Dinámica
**Objetivo:** Cálculo preciso de indicadores comerciales basado en las dimensiones activas del usuario.

- [x] **Paso 8.1:** Mapeo y normalización de columnas del CSV contra `dimension_categories`.
- [x] **Paso 8.2:** Agrupación y conteo por estatus activos; etiquetado `"Sin catalogar"` para no coincidentes.
- [x] **Paso 8.3:** Cálculo de tasa de conversión dinámica (`is_conversion = 1`).
- [x] **Paso 8.4:** Cruces comerciales: responsable, producto, origen, medio y prioridad, además del valor estimado opcional.
- [x] **Paso 8.5:** Reconciliación de totales contra filas válidas y comando `analyze_csv`.
- [x] **Paso 8.6:** Pruebas unitarias de métricas y casos de datos incompletos.

**Verificación:** 63 pruebas Rust aprobadas (dominio de métricas, comandos y regresión de limpieza), `cargo fmt --check` y `cargo clippy --all-targets -- -D warnings` limpios; 53 pruebas frontend aprobadas y `pnpm build` correcto. El motor normaliza encabezados y valores, conserva las categorías activas con conteo cero, distingue `Sin dato`/`Sin estatus`/`Sin catalogar`, calcula conversión solo con categorías activas marcadas y reconcilia desgloses, cruces y valor estimado. La Fase 8 no genera XLSX; eso corresponde a la Fase 9.

---

## Fase 9 — Generación XLSX (Modo Individual)
**Objetivo:** Generación completa de reportes Excel con `rust_xlsxwriter` respetando estilos personalizados.

- [x] **Paso 9.1:** Integración de `rust_xlsxwriter`.
- [x] **Paso 9.2:** Hoja **Resumen:** tablas métricas, conteos y gráficos con paleta activa.
- [x] **Paso 9.3:** Hoja **Análisis comercial:** tablas cruzadas y gráficos.
- [x] **Paso 9.4:** Hoja **Seguimiento:** oportunidades y fechas de contacto.
- [x] **Paso 9.5:** Hoja **Datos RAW:** datos limpios con encabezados originales y filtros automáticos.
- [x] **Paso 9.6:** Exportación a la ruta configurada evitando sobrescritura accidental.
- [x] **Paso 9.7:** Pruebas de integración de generación y validación de hojas.

**Verificación:** 92 pruebas Rust aprobadas (incluye generación XLSX, nombres multibyte, RAW como texto, fechas de seguimiento frente a fechas de referencia, cero registros, encabezados duplicados y reemplazo seguro) y 88 pruebas frontend aprobadas (`HomeScreen.export`, `OverwriteDialog`, helpers de lote y tipos de error). `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `pnpm test` y `pnpm build` correctos. El flujo Individual genera **Resumen**, **Análisis comercial**, **Seguimiento** y **Datos RAW** con seis gráficos, colores de las categorías activas, confirmación de sobrescritura de tres acciones y acciones para abrir el archivo o mostrar su carpeta. Las fechas de creación/registro se muestran como referencia y nunca alimentan la fecha próxima de seguimiento; los archivos existentes solo se reemplazan con confirmación explícita.

---

## Fase 10 — Exportación Múltiple (Lote)
**Objetivo:** Procesamiento en lote generando un archivo independiente por cada CSV, decidido automáticamente por la cantidad seleccionada.

- [x] **Paso 10.1:** Procesamiento secuencial de múltiples CSV sin selector de modo.
- [x] **Paso 10.2:** Generación de nombres no colisionantes con sufijos distintivos.
- [x] **Paso 10.3:** Reporte de progreso global y detalle de archivos exitosos/fallidos.
- [x] **Paso 10.4:** Pruebas de integración con múltiples archivos.

**Verificación:** 121 pruebas Rust y 111 pruebas frontend aprobadas; `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `pnpm test` y `pnpm build` correctos. La cantidad de archivos decide el flujo: uno usa el formulario individual y varios se procesan como lote. Cada archivo conserva sus propias reglas de limpieza y genera un XLSX o PDF independiente. Los nombres se componen como `<base>_<csv>.<formato>` (o `<csv>.<formato>` si la base está vacía), los duplicados dentro del lote reciben ` (2)`, ` (3)`, etc., y una colisión en disco se reintenta automáticamente con el nombre alternativo del backend. El panel muestra progreso global, estado por archivo, totales, advertencias, errores parciales y acciones para abrir o revelar cada reporte. Ningún archivo existente se sobrescribe en lote.

---

## Fase 11 — Mantenimiento de Biblioteca, Reportes y Pulido General
**Objetivo:** Limpieza de catálogo, reportes ejecutivos, tema visual y consistencia de la experiencia en español de México.

- [x] **Paso 11.1:** Acciones para limpiar referencias huérfanas o vaciar catálogo con confirmación.
- [x] **Paso 11.2:** Revisión de accesibilidad, contrastes de color, navegación por teclado y textos en español `es-MX`.
- [x] **Paso 11.3:** Manejo exhaustivo de estados de carga, avisos y errores accionables.
- [x] **Paso 11.4:** Métricas comerciales completas: valor estimado por estatus, tasas de participación y reconciliación de totales.
- [x] **Paso 11.5:** Exportación XLSX y PDF ejecutivo con selector de formato, gráficas vectoriales y tablas agregadas.
- [x] **Paso 11.6:** Tema claro/oscuro manual persistido y pantalla de bienvenida posterior al onboarding.
- [x] **Paso 11.7:** Correcciones de observaciones de uso:
  - [x] Procesamiento automático por cantidad de archivos (sin selector Individual/Múltiple).
  - [x] Drag-and-drop nativo de Tauri v2 corregido.
  - [x] Registro automático de CSV procesados en la biblioteca (upsert por ruta, conserva alias).
  - [x] Acciones para abrir el reporte generado y mostrarlo en su carpeta.
  - [x] Iconografía de limpieza unificada con `BroomSparkles`.
  - [x] Formulario de nombre, formato y carpeta responsive; ruta manual solo para una exportación individual y sin alterar la predeterminada.
  - [x] Paginación de vista previa con 10 (predeterminado), 15, 20, 30, 50, 100 y todos.
  - [x] Sumas de valor estimado en `0.00` cuando no hay valores y columnas de participación `% del total` en todo el análisis comercial.
- [x] **Paso 11.8:** Ejecución y validación de suite completa.

**Verificación:** 121 pruebas Rust y 111 pruebas frontend aprobadas; `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `pnpm test` y `pnpm build` correctos. Los archivos procesados se registran en la biblioteca sin duplicar rutas y sin perder alias; los reportes se pueden abrir o revelar desde la app; la carpeta manual de una exportación individual se valida y no se persiste. La vista previa muestra hasta 1000 filas y permite cambiar el tamaño de página sin recargar el archivo. El XLSX y el PDF usan `% del total` en el análisis comercial y muestran `0.00` cuando una suma no tiene valores válidos. El formulario de salida reorganiza nombre, formato y carpeta en una fila amplia y separa la acción principal, de modo que los nombres y rutas largas se lean completos en pantalla completa; además muestra una vista previa del archivo final y se apila en una o dos columnas en ventanas estrechas.

---

## Fase 12 — Empaquetado y Validación de Escritorio
**Objetivo:** Ejecutables e instaladores validados sin dependencias externas.

- [x] **Paso 12.1:** Configurar metadatos, iconos, título, tamaño mínimo de ventana y permisos en Tauri v2.
- [x] **Paso 12.2:** Compilación de release (`pnpm tauri build`) con bundles DEB, RPM y AppImage.
- [x] **Paso 12.3:** Verificación de funcionamiento offline: el binario inicia sin errores y el código no contiene clientes HTTP ni llamadas a servicios remotos.
- [x] **Paso 12.4:** Documentación final de uso, requisitos, comandos de desarrollo, pruebas y compilación (`README.md` raíz y guía técnica en la aplicación), licencia MIT (`LICENSE`) y metadatos de autoría en `package.json`, `Cargo.toml` y `tauri.conf.json`.

**Verificación:** `pnpm tauri build` generó `ChatGR Reportes_0.1.0_amd64.deb` (8.52 MiB), `ChatGR Reportes-0.1.0-1.x86_64.rpm` (8.52 MiB) y `ChatGR Reportes_0.1.0_amd64.AppImage` (113.18 MiB) en `src-tauri/target/release/bundle/`. El binario de release inició correctamente en el entorno de escritorio disponible. La aplicación no incorpora backend HTTP ni telemetría; la base SQLite y los reportes permanecen locales. Los bundles acreditan a `thefunadou` como mantenedor y el proyecto se distribuye bajo licencia MIT. La validación visual completa de cada flujo y la instalación limpia en otros sistemas operativos queda como prueba manual previa a la distribución.
