use crate::commands::csv::read_and_clean_csv;
use crate::commands::settings::validate_export_folder_path;
use crate::domain::cleaning::{CleaningRules, CleaningSummary};
use crate::domain::metrics::{MetricsEngine, ReportMetrics};
use crate::domain::models::{DimensionCategory, GeneratedReportItem};
use crate::domain::report::{
    DEFAULT_REPORT_TITLE, ExportReportResult, ReportError, ReportFormat, normalize_output_name,
    normalize_report_title, resolve_target_path,
};
use crate::domain::report_data::ReportData;
use crate::infrastructure::excel_writer::build_report;
use crate::infrastructure::pdf_writer::build_pdf_report;
use crate::state::AppState;
use chrono::Local;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use tauri::State;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CsvAnalysisResult {
    pub cleaning: CleaningSummary,
    pub metrics: ReportMetrics,
}

/// Analyzes a CSV after applying the in-memory cleaning rules.
///
/// The command is executed on Tauri's synchronous thread pool so reading and
/// analyzing a large export does not block the webview. The database lock is
/// released before the file is read.
#[tauri::command(async)]
pub fn analyze_csv(
    state: State<'_, AppState>,
    path: String,
    rules: CleaningRules,
    delimiter: Option<String>,
) -> Result<CsvAnalysisResult, String> {
    let categories = {
        let db = state.db.lock().map_err(|error| error.to_string())?;
        db.get_categories(None).map_err(|error| error.to_string())?
    };

    analyze_csv_with_categories(&path, rules, delimiter, &categories)
}

pub(crate) fn analyze_csv_with_categories(
    path: &str,
    rules: CleaningRules,
    delimiter: Option<String>,
    categories: &[DimensionCategory],
) -> Result<CsvAnalysisResult, String> {
    let cleaned = read_and_clean_csv(path, &rules, delimiter)?;
    let metrics = MetricsEngine::analyze(&cleaned.headers, &cleaned.rows, categories)?;

    Ok(CsvAnalysisResult {
        cleaning: cleaned.summary,
        metrics,
    })
}

pub(crate) struct ExportContext<'a> {
    pub folder: &'a str,
    pub categories: &'a [DimensionCategory],
    pub output_name: &'a str,
    pub report_title: Option<&'a str>,
    pub overwrite: bool,
    pub format: ReportFormat,
}

/// Generates one XLSX or PDF for the selected CSV using the active categories.
///
/// The report is built in memory first; the file is then written through a
/// temporary sibling and renamed, so a generation error never leaves a partial
/// file behind. `format` is optional for compatibility; absent means XLSX.
///
/// `output_folder` is an optional per-export folder used only by the single
/// file flow. It is validated but never persisted; the default folder keeps
/// living in `app_settings`.
// Tauri exposes command arguments directly to the frontend. Grouping them in a
// struct would only move the same fields behind another IPC layer.
#[allow(clippy::too_many_arguments)]
#[tauri::command(async)]
pub fn export_report(
    state: State<'_, AppState>,
    path: String,
    rules: CleaningRules,
    delimiter: Option<String>,
    output_name: String,
    output_folder: Option<String>,
    overwrite: bool,
    format: Option<ReportFormat>,
    report_title: Option<String>,
) -> Result<ExportReportResult, ReportError> {
    let (default_folder, categories) = {
        let db = state
            .db
            .lock()
            .map_err(|error| ReportError::write_failed(error.to_string()))?;
        let settings = db
            .get_app_settings()
            .map_err(|error| ReportError::read_failed(error.to_string()))?;
        let categories = db
            .get_categories(None)
            .map_err(|error| ReportError::read_failed(error.to_string()))?;
        (settings.default_export_path, categories)
    };

    let folder = resolve_export_folder(&default_folder, output_folder.as_deref())?;

    let mut result = export_report_with_context(
        &path,
        rules,
        delimiter,
        &ExportContext {
            folder: &folder,
            categories: &categories,
            output_name: &output_name,
            report_title: report_title.as_deref(),
            overwrite,
            format: format.unwrap_or_default(),
        },
    )?;

    // The CSV that was processed becomes part of the local library. A failure
    // here must never discard an already written report, so it is a warning.
    let source_file_name = Path::new(&path)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("archivo.csv")
        .to_string();
    let source_size = fs::metadata(&path).ok().map(|metadata| metadata.len());

    let registration = state
        .db
        .lock()
        .map_err(|error| error.to_string())
        .map(|db| {
            register_export_in_library(&db, &path, &source_file_name, source_size, &mut result)
        });

    if let Err(error) = registration {
        result.warnings.push(format!(
            "El reporte se generó, pero no se pudo actualizar la biblioteca: {error}"
        ));
    }

    Ok(result)
}

/// Registers the processed CSV and the generated report in the local library.
///
/// Both writes are best-effort: the report file already exists, so a SQLite
/// failure is reported as a warning and never turns a successful export into
/// an error.
pub(crate) fn register_export_in_library(
    db: &crate::infrastructure::database::Database,
    source_route: &str,
    source_file_name: &str,
    source_size: Option<u64>,
    result: &mut ExportReportResult,
) {
    if let Err(error) = db.touch_source_file(source_route, source_file_name, source_size) {
        result.warnings.push(format!(
            "El reporte se generó, pero no se pudo registrar el CSV en la biblioteca: {error}"
        ));
    }

    let report_size = fs::metadata(&result.file_path)
        .ok()
        .map(|metadata| metadata.len());
    let report = GeneratedReportItem {
        id: String::new(),
        source_route: source_route.to_string(),
        source_file_name: source_file_name.to_string(),
        report_route: result.file_path.clone(),
        report_file_name: result.file_name.clone(),
        folder: result.folder.clone(),
        format: result.format,
        total_records: result.total_records,
        conversion_records: result.conversion_records,
        generated_at: Local::now().format("%Y-%m-%d %H:%M").to_string(),
        file_size: report_size,
        is_available: true,
    };

    if let Err(error) = db.upsert_generated_report(&report) {
        result.warnings.push(format!(
            "El reporte se generó, pero no se pudo registrar en la biblioteca de reportes: {error}"
        ));
    }
}

/// Chooses the folder for one export without changing the persisted default.
///
/// An empty or absent value means "use the default". A custom value must be an
/// absolute path; existence and write permissions are checked later by
/// [`validate_export_folder_path`].
pub(crate) fn resolve_export_folder(
    default_folder: &str,
    custom_folder: Option<&str>,
) -> Result<String, ReportError> {
    match custom_folder
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        None => Ok(default_folder.to_string()),
        Some(folder) => {
            if !Path::new(folder).is_absolute() {
                return Err(ReportError::folder_not_writable(
                    "Escribe una ruta absoluta o elige la carpeta con el botón.",
                ));
            }
            Ok(folder.to_string())
        }
    }
}

pub(crate) fn export_report_with_context(
    path: &str,
    rules: CleaningRules,
    delimiter: Option<String>,
    context: &ExportContext<'_>,
) -> Result<ExportReportResult, ReportError> {
    let started = Instant::now();

    validate_export_folder_path(context.folder).map_err(ReportError::folder_not_writable)?;

    let cleaned = read_and_clean_csv(path, &rules, delimiter).map_err(ReportError::read_failed)?;
    let metrics = MetricsEngine::analyze(&cleaned.headers, &cleaned.rows, context.categories)
        .map_err(ReportError::read_failed)?;

    let file_name = normalize_output_name(context.output_name, context.format)?;
    let target = resolve_target_path(Path::new(context.folder), &file_name, context.overwrite)?;
    let report_title = normalize_report_title(context.report_title)?;
    let report_title = report_title.as_deref().unwrap_or(DEFAULT_REPORT_TITLE);

    let source_file_name = Path::new(path)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("archivo.csv");
    let generated_at = Local::now().format("%Y-%m-%d %H:%M").to_string();

    let report_data = ReportData {
        source_file_name,
        generated_at: &generated_at,
        report_title,
        metrics: &metrics,
        cleaning: &cleaned.summary,
        headers: &cleaned.headers,
        rows: &cleaned.rows,
    };
    let bytes = match context.format {
        ReportFormat::Xlsx => build_report(&report_data)?,
        ReportFormat::Pdf => build_pdf_report(&report_data)?,
    };

    write_atomic(&target, &bytes, context.overwrite, context.format)?;

    let warnings = collect_warnings(&cleaned.summary, &metrics);

    Ok(ExportReportResult {
        file_path: target.to_string_lossy().to_string(),
        file_name,
        folder: context.folder.to_string(),
        format: context.format,
        total_records: metrics.total_records,
        conversion_records: metrics.conversion_records,
        warnings,
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}

fn collect_warnings(cleaning: &CleaningSummary, metrics: &ReportMetrics) -> Vec<String> {
    let mut warnings = Vec::new();
    for warning in cleaning.warnings.iter().chain(metrics.warnings.iter()) {
        if !warnings.iter().any(|existing| existing == warning) {
            warnings.push(warning.clone());
        }
    }
    warnings
}

fn collision_error(folder: &Path, file_name: &str) -> ReportError {
    match resolve_target_path(folder, file_name, false) {
        Err(error) => error,
        Ok(_) => ReportError::file_exists(
            file_name,
            crate::domain::report::alternative_name(file_name, 1),
        ),
    }
}

fn write_atomic(
    target: &Path,
    bytes: &[u8],
    allow_overwrite: bool,
    format: ReportFormat,
) -> Result<(), ReportError> {
    let parent = target.parent().ok_or_else(|| {
        ReportError::write_failed("La ruta de destino no tiene una carpeta válida.")
    })?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let extension = format.extension();
    let temporary = parent.join(format!(
        ".thef-report-{}-{stamp}.{extension}.tmp",
        std::process::id()
    ));

    fs::write(&temporary, bytes).map_err(|error| {
        ReportError::write_failed(format!(
            "No se pudo escribir el archivo temporal del reporte: {error}"
        ))
    })?;

    let fallback_name = format!("reporte.{extension}");
    let target_file_name = target
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(&fallback_name);

    // `rename` replaces the destination on Unix. Re-check right before moving
    // the temporary file so an unconfirmed overwrite is rejected even if the
    // target appeared after the initial resolution.
    if !allow_overwrite && target.exists() {
        let _ = fs::remove_file(&temporary);
        return Err(collision_error(parent, target_file_name));
    }

    match fs::rename(&temporary, target) {
        Ok(()) => Ok(()),
        Err(first_error) => {
            if !target.exists() {
                let _ = fs::remove_file(&temporary);
                return Err(ReportError::write_failed(format!(
                    "No se pudo guardar el reporte en «{}»: {first_error}",
                    target.display()
                )));
            }

            if !allow_overwrite {
                let _ = fs::remove_file(&temporary);
                return Err(collision_error(parent, target_file_name));
            }

            let backup = parent.join(format!(
                ".thef-report-{}-{stamp}.{extension}.bak",
                std::process::id()
            ));

            fs::rename(target, &backup).map_err(|error| {
                let _ = fs::remove_file(&temporary);
                ReportError::write_failed(format!(
                    "No se pudo respaldar el archivo existente «{}»: {error}",
                    target.display()
                ))
            })?;

            match fs::rename(&temporary, target) {
                Ok(()) => {
                    let _ = fs::remove_file(&backup);
                    Ok(())
                }
                Err(error) => {
                    let _ = fs::rename(&backup, target);
                    let _ = fs::remove_file(&temporary);
                    Err(ReportError::write_failed(format!(
                        "No se pudo reemplazar el archivo existente «{}»: {error}",
                        target.display()
                    )))
                }
            }
        }
    }
}

/// Validates a generated report before handing it to the operating system.
///
/// Only absolute paths to existing `.xlsx`/`.pdf` files are accepted, so the
/// frontend cannot use these commands to open arbitrary files or URLs.
pub(crate) fn validate_report_path(path: &str) -> Result<PathBuf, String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err("Selecciona el reporte que deseas abrir.".into());
    }

    let candidate = PathBuf::from(trimmed);
    if !candidate.is_absolute() {
        return Err(
            "La ruta del reporte no es válida. Vuelve a generarlo desde la aplicación.".into(),
        );
    }

    if !candidate.exists() {
        return Err(format!(
            "El archivo «{}» ya no existe. Puede que se haya movido o eliminado.",
            candidate.display()
        ));
    }

    if !candidate.is_file() {
        return Err("La ruta seleccionada no corresponde a un archivo.".into());
    }

    let extension = candidate
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if extension != "xlsx" && extension != "pdf" {
        return Err("Solo se pueden abrir reportes generados en formato XLSX o PDF.".into());
    }

    Ok(candidate)
}

#[tauri::command]
pub fn open_report_file(path: String) -> Result<(), String> {
    let target = validate_report_path(&path)?;
    tauri_plugin_opener::open_path(target.to_string_lossy().to_string(), None::<String>)
        .map_err(|error| format!("No se pudo abrir el reporte: {error}"))
}

#[tauri::command]
pub fn reveal_report_in_folder(path: String) -> Result<(), String> {
    let target = validate_report_path(&path)?;
    tauri_plugin_opener::reveal_item_in_dir(target)
        .map_err(|error| format!("No se pudo mostrar el reporte en su carpeta: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::report::ReportErrorCode;
    use crate::infrastructure::database::Database;
    use calamine::{Data, Reader, open_workbook_auto};
    use std::io::{Read, Write};
    use std::path::PathBuf;
    use tempfile::{NamedTempFile, TempDir};

    fn seeded_categories() -> Vec<DimensionCategory> {
        Database::new_in_memory()
            .expect("in-memory database")
            .get_categories(None)
            .expect("seeded categories")
    }

    fn write_source_csv(directory: &TempDir, content: &str) -> PathBuf {
        let path = directory.path().join("fuente.csv");
        std::fs::write(&path, content).expect("write source csv");
        path
    }

    fn export_with(
        directory: &TempDir,
        content: &str,
        output_name: &str,
        overwrite: bool,
    ) -> Result<ExportReportResult, ReportError> {
        export_with_rules(
            directory,
            content,
            CleaningRules::default(),
            output_name,
            overwrite,
        )
    }

    fn export_with_rules(
        directory: &TempDir,
        content: &str,
        rules: CleaningRules,
        output_name: &str,
        overwrite: bool,
    ) -> Result<ExportReportResult, ReportError> {
        export_with_rules_and_format(
            directory,
            content,
            rules,
            output_name,
            overwrite,
            ReportFormat::Xlsx,
        )
    }

    fn export_with_format(
        directory: &TempDir,
        content: &str,
        output_name: &str,
        format: ReportFormat,
    ) -> Result<ExportReportResult, ReportError> {
        export_with_rules_and_format(
            directory,
            content,
            CleaningRules::default(),
            output_name,
            false,
            format,
        )
    }

    fn export_with_rules_and_format(
        directory: &TempDir,
        content: &str,
        rules: CleaningRules,
        output_name: &str,
        overwrite: bool,
        format: ReportFormat,
    ) -> Result<ExportReportResult, ReportError> {
        let source = write_source_csv(directory, content);
        let categories = seeded_categories();
        export_report_with_context(
            &source.to_string_lossy(),
            rules,
            None,
            &ExportContext {
                folder: directory.path().to_str().expect("utf8 temp path"),
                categories: &categories,
                output_name,
                report_title: None,
                overwrite,
                format,
            },
        )
    }

    fn export_with_title(
        directory: &TempDir,
        content: &str,
        output_name: &str,
        report_title: &str,
        format: ReportFormat,
    ) -> Result<ExportReportResult, ReportError> {
        let source = write_source_csv(directory, content);
        let categories = seeded_categories();
        export_report_with_context(
            &source.to_string_lossy(),
            CleaningRules::default(),
            None,
            &ExportContext {
                folder: directory.path().to_str().expect("utf8 temp path"),
                categories: &categories,
                output_name,
                report_title: Some(report_title),
                overwrite: false,
                format,
            },
        )
    }

    fn find_label_row(range: &calamine::Range<Data>, label: &str, column: usize) -> Option<usize> {
        (0..range.height()).find(|row| {
            matches!(
                range.get((*row, column)),
                Some(Data::String(value)) if value == label
            )
        })
    }

    fn cell_string(range: &calamine::Range<Data>, row: usize, column: usize) -> Option<String> {
        match range.get((row, column)) {
            Some(Data::String(value)) => Some(value.clone()),
            _ => None,
        }
    }

    fn cell_number(range: &calamine::Range<Data>, row: usize, column: usize) -> Option<f64> {
        match range.get((row, column)) {
            Some(Data::Float(value)) => Some(*value),
            Some(Data::Int(value)) => Some(*value as f64),
            _ => None,
        }
    }

    fn chart_count(path: &str) -> usize {
        let file = std::fs::File::open(path).expect("open workbook");
        let mut archive = zip::ZipArchive::new(file).expect("zip archive");
        let len = archive.len();
        let mut count = 0;
        for index in 0..len {
            if let Ok(entry) = archive.by_index(index)
                && let Ok(name) = entry.name()
                && name.starts_with("xl/charts/chart")
                && name.ends_with(".xml")
            {
                count += 1;
            }
        }
        count
    }

    fn zip_entry(path: &str, name: &str) -> String {
        let file = std::fs::File::open(path).expect("open workbook");
        let mut archive = zip::ZipArchive::new(file).expect("zip archive");
        let mut entry = archive.by_name(name).expect("zip entry");
        let mut content = String::new();
        entry.read_to_string(&mut content).expect("read zip entry");
        content
    }

    fn chart_xml(path: &str) -> Vec<String> {
        let file = std::fs::File::open(path).expect("open workbook");
        let mut archive = zip::ZipArchive::new(file).expect("zip archive");
        let len = archive.len();
        let mut charts = Vec::new();
        for index in 0..len {
            if let Ok(mut entry) = archive.by_index(index) {
                let name = entry.name().ok().map(|name| name.to_string());
                if let Some(name) = name
                    && name.starts_with("xl/charts/chart")
                    && name.ends_with(".xml")
                {
                    let mut content = String::new();
                    entry.read_to_string(&mut content).expect("read chart xml");
                    charts.push(content);
                }
            }
        }
        charts
    }

    fn chart_type_count(path: &str, tag: &str) -> usize {
        chart_xml(path)
            .iter()
            .filter(|content| content.contains(tag))
            .count()
    }

    const SAMPLE_CSV: &str = "nombre,telefono,email,estatus,prioridad,origen,medio,responsable,producto,valor_estimado,proximo_contacto\n\
Juan,00123,juan@example.com,compra,alta,whatsapp,campana,Ana,Plan A,100,2026-12-01\n\
Ana,00234,,nuevo,media,organico,referido,Luis,Plan B,200,2026-11-30\n\
Pedro,00345,pedro@example.com,sin respuesta,baja,web,campana,Ana,Plan A,,2026-11-29\n\
Luis,00456,,,media,instagram,organico,Ana,Plan C,,\n";

    #[test]
    fn test_resolve_export_folder_uses_default_or_absolute_custom() {
        assert_eq!(
            resolve_export_folder("/tmp/reportes", None).expect("default"),
            "/tmp/reportes"
        );
        assert_eq!(
            resolve_export_folder("/tmp/reportes", Some("   ")).expect("blank"),
            "/tmp/reportes"
        );

        let custom = if cfg!(windows) {
            "C:\\Reportes\\Temporales"
        } else {
            "/tmp/reportes-temporales"
        };
        assert_eq!(
            resolve_export_folder("/tmp/reportes", Some(custom)).expect("custom"),
            custom
        );

        let error = resolve_export_folder("/tmp/reportes", Some("reportes"))
            .expect_err("relative custom folder");
        assert_eq!(error.code, ReportErrorCode::FolderNotWritable);
        assert!(error.message.contains("ruta absoluta"));
    }

    #[test]
    fn test_validate_report_path_accepts_only_existing_reports() {
        let temp = tempfile::tempdir().expect("temp dir");

        let xlsx = temp.path().join("reporte.xlsx");
        std::fs::write(&xlsx, b"x").expect("seed xlsx");
        assert!(validate_report_path(xlsx.to_str().expect("utf8 path")).is_ok());

        let pdf = temp.path().join("reporte.PDF");
        std::fs::write(&pdf, b"x").expect("seed pdf");
        assert!(validate_report_path(pdf.to_str().expect("utf8 path")).is_ok());

        let txt = temp.path().join("notas.txt");
        std::fs::write(&txt, b"x").expect("seed txt");
        assert!(validate_report_path(txt.to_str().expect("utf8 path")).is_err());

        assert!(validate_report_path("reporte.xlsx").is_err());
        assert!(validate_report_path(temp.path().to_str().expect("utf8 path")).is_err());

        let missing = temp.path().join("no-existe.pdf");
        assert!(validate_report_path(missing.to_str().expect("utf8 path")).is_err());
    }

    #[test]
    fn test_export_registration_tracks_source_and_generated_report() {
        let temp = tempfile::tempdir().expect("temp dir");
        let mut result = export_with(&temp, SAMPLE_CSV, "registro", false).expect("export report");
        let source = temp.path().join("fuente.csv");
        let db = Database::new_in_memory().expect("in-memory database");

        register_export_in_library(
            &db,
            &source.to_string_lossy(),
            "fuente.csv",
            Some(42),
            &mut result,
        );

        assert!(result.warnings.is_empty(), "{:?}", result.warnings);
        assert_eq!(
            db.get_source_files(None).expect("source library").len(),
            1,
            "the processed CSV is registered"
        );

        let reports = db.get_generated_reports(None).expect("report library");
        assert_eq!(reports.len(), 1);
        assert_eq!(reports[0].report_route, result.file_path);
        assert_eq!(reports[0].report_file_name, "registro.xlsx");
        assert_eq!(reports[0].total_records, 4);
        assert_eq!(reports[0].conversion_records, 1);
        assert!(reports[0].is_available);
    }

    #[test]
    fn test_export_report_commercial_analysis_uses_share_of_total() {
        let temp = tempfile::tempdir().expect("temp dir");
        let csv = "nombre,estatus,responsable,producto\n\
A,compra,Ana,Plan A\n\
B,nuevo,Luis,Plan B\n\
C,compra,Ana,Plan A\n\
D,contactado,Pedro,Plan C\n";
        let result = export_with(&temp, csv, "participacion", false).expect("export report");

        let mut workbook = open_workbook_auto(&result.file_path).expect("open workbook");
        let commercial = workbook
            .worksheet_range("Análisis comercial")
            .expect("commercial sheet");

        let header = find_label_row(&commercial, "Responsable", 0).expect("responsible header");
        assert_eq!(
            cell_string(&commercial, header, 3).as_deref(),
            Some("Tasa de venta")
        );
        assert_eq!(
            cell_string(&commercial, header, 4).as_deref(),
            Some("% del total")
        );

        let ana = find_label_row(&commercial, "Ana", 0).expect("Ana row");
        assert_eq!(cell_number(&commercial, ana, 3), Some(1.0));
        assert!((cell_number(&commercial, ana, 4).expect("Ana share") - 0.5).abs() < 1e-9);
        let luis = find_label_row(&commercial, "Luis", 0).expect("Luis row");
        assert_eq!(cell_number(&commercial, luis, 3), Some(0.0));
        assert!((cell_number(&commercial, luis, 4).expect("Luis share") - 0.25).abs() < 1e-9);

        let responsible_total = (header..commercial.height())
            .find(|row| cell_string(&commercial, *row, 0).as_deref() == Some("Total"))
            .expect("responsible total");
        assert!(
            (cell_number(&commercial, responsible_total, 3).expect("total rate") - 0.5).abs()
                < 1e-9
        );

        let product_section =
            find_label_row(&commercial, "Ventas por producto", 0).expect("product section");
        assert_eq!(
            cell_string(&commercial, product_section + 1, 3).as_deref(),
            Some("% del total")
        );
        let plan_a = (product_section..commercial.height())
            .find(|row| cell_string(&commercial, *row, 0).as_deref() == Some("Plan A"))
            .expect("Plan A row");
        assert!((cell_number(&commercial, plan_a, 3).expect("Plan A share") - 1.0).abs() < 1e-9);
    }

    #[test]
    fn test_export_report_estimated_value_by_status_uses_zero_without_values() {
        let temp = tempfile::tempdir().expect("temp dir");
        let csv = "nombre,estatus,valor_estimado\nA,compra,\nB,nuevo,\n";
        let result = export_with(&temp, csv, "valor_cero", false).expect("export report");

        let mut workbook = open_workbook_auto(&result.file_path).expect("open workbook");
        let summary = workbook.worksheet_range("Resumen").expect("summary sheet");
        let section = find_label_row(&summary, "Valor de cotización por estatus", 0)
            .expect("estimated section");

        let compra = (section..summary.height())
            .find(|row| cell_string(&summary, *row, 0).as_deref() == Some("Compra"))
            .expect("Compra row");
        assert_eq!(cell_number(&summary, compra, 1), Some(0.0));

        let total = (section..summary.height())
            .find(|row| cell_string(&summary, *row, 0).as_deref() == Some("Total"))
            .expect("total row");
        assert_eq!(cell_number(&summary, total, 1), Some(0.0));
    }

    #[test]
    fn test_export_report_pdf_uses_share_of_total_and_zero_sums() {
        let temp = tempfile::tempdir().expect("temp dir");
        let result = export_with_format(&temp, SAMPLE_CSV, "participacion_pdf", ReportFormat::Pdf)
            .expect("export pdf");

        let text = pdf_text(&result.file_path);
        assert!(text.contains("% leads"));
        assert!(text.contains("% ventas"));
        assert!(text.contains("75.0%"));
        assert!(text.contains("25.0%"));

        let zero_temp = tempfile::tempdir().expect("temp dir");
        let zero = export_with_format(
            &zero_temp,
            "nombre,estatus,valor_estimado\nA,compra,\nB,nuevo,\n",
            "valor_cero_pdf",
            ReportFormat::Pdf,
        )
        .expect("export zero pdf");
        assert!(pdf_text(&zero.file_path).contains("0.00"));
    }

    #[test]
    fn test_export_report_generates_expected_workbook() {
        let temp = tempfile::tempdir().expect("temp dir");
        let result =
            export_with(&temp, SAMPLE_CSV, "reporte_clientes", false).expect("export report");

        assert_eq!(result.file_name, "reporte_clientes.xlsx");
        assert_eq!(result.total_records, 4);
        assert_eq!(result.conversion_records, 1);
        assert!(std::path::Path::new(&result.file_path).exists());

        let mut workbook = open_workbook_auto(&result.file_path).expect("open workbook");
        assert_eq!(
            workbook.sheet_names(),
            vec![
                "Resumen".to_string(),
                "Análisis comercial".to_string(),
                "Seguimiento".to_string(),
                "Datos RAW".to_string(),
                "Guía de lectura".to_string(),
                "Base de filtro".to_string()
            ]
        );

        let summary = workbook.worksheet_range("Resumen").expect("summary sheet");
        let leads_row = find_label_row(&summary, "Total de leads", 0).expect("leads KPI");
        assert_eq!(cell_number(&summary, leads_row + 1, 0), Some(4.0));
        let conversions_row =
            find_label_row(&summary, "Ventas realizadas", 2).expect("conversion KPI");
        assert_eq!(cell_number(&summary, conversions_row + 1, 2), Some(1.0));
        let rate_row = find_label_row(&summary, "Tasa de venta", 4).expect("rate KPI");
        let rate = cell_number(&summary, rate_row + 1, 4).expect("rate value");
        assert!((rate - 0.25).abs() < 1e-9);
        let value_row =
            find_label_row(&summary, "Valor de cotización total", 6).expect("estimated KPI");
        assert_eq!(cell_number(&summary, value_row + 1, 6), Some(300.0));
        assert!(find_label_row(&summary, "Sin estatus", 0).is_some());
        assert!(find_label_row(&summary, "Valor de cotización por estatus", 0).is_some());
        assert!(find_label_row(&summary, "Valor de cotización por producto", 0).is_some());

        let commercial = workbook
            .worksheet_range("Análisis comercial")
            .expect("commercial sheet");
        let ana_row = find_label_row(&commercial, "Ana", 0).expect("Ana group");
        assert_eq!(cell_number(&commercial, ana_row, 1), Some(3.0));
        assert_eq!(cell_number(&commercial, ana_row, 2), Some(1.0));

        let follow_up = workbook
            .worksheet_range("Seguimiento")
            .expect("follow-up sheet");
        let pedro_row = find_label_row(&follow_up, "Pedro", 1).expect("Pedro row");
        let ana_follow_row = find_label_row(&follow_up, "Ana", 1).expect("Ana follow row");
        let luis_row = find_label_row(&follow_up, "Luis", 1).expect("Luis row");
        assert!(pedro_row < ana_follow_row);
        assert!(ana_follow_row < luis_row);

        let raw = workbook.worksheet_range("Datos RAW").expect("raw sheet");
        assert_eq!(raw.height(), 5);
        assert_eq!(cell_string(&raw, 0, 0).as_deref(), Some("nombre"));
        assert_eq!(cell_string(&raw, 1, 1).as_deref(), Some("00123"));

        let guide = workbook
            .worksheet_range("Guía de lectura")
            .expect("guide sheet");
        for label in [
            "Ventas realizadas",
            "Sin catalogar",
            "Valor de cotización reconocido",
            "Lead sin valor de cotización",
            "Valor de cotización por producto",
        ] {
            assert!(
                find_label_row(&guide, label, 0).is_some(),
                "missing guide row: {label}"
            );
        }
        assert!((0..guide.height()).any(|row| {
            cell_string(&guide, row, 1).is_some_and(|text| text.contains("valor_estimado"))
        }));

        assert_eq!(chart_count(&result.file_path), 8);
        assert_eq!(chart_type_count(&result.file_path, "<c:pieChart>"), 3);
        assert_eq!(chart_type_count(&result.file_path, "<c:barChart>"), 5);

        let workbook_xml = zip_entry(&result.file_path, "xl/workbook.xml");
        assert!(workbook_xml.contains("Base de filtro"));
        assert!(workbook_xml.contains("state=\"hidden\""));
        assert!(workbook_xml.contains("ListaResponsables"));
        assert!(workbook_xml.contains("ResponsableSeleccionado"));
    }

    #[test]
    fn test_export_report_responsible_filter_has_formulas_validation_and_cached_values() {
        let temp = tempfile::tempdir().expect("temp dir");
        let result =
            export_with(&temp, SAMPLE_CSV, "filtro_responsable", false).expect("export report");

        let mut workbook = open_workbook_auto(&result.file_path).expect("open workbook");
        let summary = workbook.worksheet_range("Resumen").expect("summary sheet");
        let selector_row =
            find_label_row(&summary, "Filtrar por responsable", 0).expect("filter label");
        assert_eq!(
            cell_string(&summary, selector_row, 1).as_deref(),
            Some("Todos")
        );
        let leads_row = find_label_row(&summary, "Total de leads", 0).expect("leads KPI");
        assert_eq!(cell_number(&summary, leads_row + 1, 0), Some(4.0));
        let conversions_row =
            find_label_row(&summary, "Ventas realizadas", 2).expect("conversion KPI");
        assert_eq!(cell_number(&summary, conversions_row + 1, 2), Some(1.0));
        let rate_row = find_label_row(&summary, "Tasa de venta", 4).expect("rate KPI");
        let rate = cell_number(&summary, rate_row + 1, 4).expect("rate value");
        assert!((rate - 0.25).abs() < 1e-9);

        let commercial = workbook
            .worksheet_range("Análisis comercial")
            .expect("commercial sheet");
        assert!(find_label_row(&commercial, "Filtro activo: Todos", 0).is_some());
        let ana_row = find_label_row(&commercial, "Ana", 0).expect("Ana group");
        assert_eq!(cell_number(&commercial, ana_row, 1), Some(3.0));
        assert_eq!(cell_number(&commercial, ana_row, 2), Some(1.0));

        let filter_base = workbook
            .worksheet_range("Base de filtro")
            .expect("filter base sheet");
        let all_row = find_label_row(&filter_base, "Todos", 0).expect("all row");
        assert_eq!(cell_number(&filter_base, all_row, 1), Some(4.0));
        assert_eq!(cell_number(&filter_base, all_row, 2), Some(1.0));
        let ana_filter_row = find_label_row(&filter_base, "Ana", 0).expect("Ana filter row");
        assert_eq!(cell_number(&filter_base, ana_filter_row, 1), Some(3.0));
        assert_eq!(cell_number(&filter_base, ana_filter_row, 2), Some(1.0));
        let luis_filter_row = find_label_row(&filter_base, "Luis", 0).expect("Luis filter row");
        assert_eq!(cell_number(&filter_base, luis_filter_row, 1), Some(1.0));
        assert_eq!(cell_number(&filter_base, luis_filter_row, 2), Some(0.0));

        let summary_xml = zip_entry(&result.file_path, "xl/worksheets/sheet1.xml");
        assert!(summary_xml.contains("SUMIF('Base de filtro'!"));
        assert!(summary_xml.contains("ResponsableSeleccionado"));
        assert!(summary_xml.contains("<dataValidation"));
        assert!(summary_xml.contains("ListaResponsables"));

        let commercial_xml = zip_entry(&result.file_path, "xl/worksheets/sheet2.xml");
        assert!(commercial_xml.contains("Filtro activo"));
        assert!(commercial_xml.contains("SUMIF('Base de filtro'!"));
    }

    #[test]
    fn test_export_report_without_responsible_has_no_filter_sheet() {
        let temp = tempfile::tempdir().expect("temp dir");
        let result = export_with(
            &temp,
            "nombre,estatus,valor_estimado\nA,compra,100\nB,nuevo,200\n",
            "sin_responsable",
            false,
        )
        .expect("export report");

        let mut workbook = open_workbook_auto(&result.file_path).expect("open workbook");
        assert_eq!(
            workbook.sheet_names(),
            vec![
                "Resumen".to_string(),
                "Análisis comercial".to_string(),
                "Seguimiento".to_string(),
                "Datos RAW".to_string(),
                "Guía de lectura".to_string()
            ]
        );

        let summary = workbook.worksheet_range("Resumen").expect("summary sheet");
        assert!(find_label_row(&summary, "Filtrar por responsable", 0).is_none());

        let workbook_xml = zip_entry(&result.file_path, "xl/workbook.xml");
        assert!(!workbook_xml.contains("ListaResponsables"));
        assert!(!workbook_xml.contains("ResponsableSeleccionado"));
        let summary_xml = zip_entry(&result.file_path, "xl/worksheets/sheet1.xml");
        assert!(!summary_xml.contains("<dataValidation"));
    }

    #[test]
    fn test_export_report_refuses_overwrite_and_accepts_confirmation() {
        let temp = tempfile::tempdir().expect("temp dir");
        let first = export_with(&temp, SAMPLE_CSV, "reporte", false).expect("first export");

        let error = export_with(&temp, SAMPLE_CSV, "reporte", false).expect_err("collision");
        assert_eq!(error.code, ReportErrorCode::FileExists);
        assert_eq!(error.suggested_name.as_deref(), Some("reporte (1).xlsx"));

        let replaced = export_with(&temp, SAMPLE_CSV, "reporte", true).expect("overwrite");
        assert_eq!(replaced.file_path, first.file_path);
        assert!(std::path::Path::new(&replaced.file_path).exists());

        let leftovers: Vec<String> = std::fs::read_dir(temp.path())
            .expect("read temp dir")
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.file_name().to_string_lossy().to_string())
            .filter(|name| {
                name.starts_with(".thef-report-")
                    && (name.ends_with(".tmp") || name.ends_with(".bak"))
            })
            .collect();
        assert!(leftovers.is_empty(), "temporary files left: {leftovers:?}");
    }

    #[test]
    fn test_export_report_validates_name_and_folder() {
        let temp = tempfile::tempdir().expect("temp dir");

        let name_error = export_with(&temp, SAMPLE_CSV, "   ", false).expect_err("empty name");
        assert_eq!(name_error.code, ReportErrorCode::InvalidName);

        let missing_folder = temp.path().join("no-existe");
        let source = write_source_csv(&temp, SAMPLE_CSV);
        let categories = seeded_categories();
        let folder_error = export_report_with_context(
            &source.to_string_lossy(),
            CleaningRules::default(),
            None,
            &ExportContext {
                folder: &missing_folder.to_string_lossy(),
                categories: &categories,
                output_name: "reporte",
                report_title: None,
                overwrite: false,
                format: ReportFormat::Xlsx,
            },
        )
        .expect_err("missing folder");
        assert_eq!(folder_error.code, ReportErrorCode::FolderNotWritable);
    }

    #[test]
    fn test_export_report_raw_preserves_headers_without_fake_email() {
        let temp = tempfile::tempdir().expect("temp dir");
        let result = export_with(
            &temp,
            "nombre,telefono,estatus\nJuan,00123,compra\nAna,00234,nuevo\n",
            "sin_email",
            false,
        )
        .expect("export report");

        let mut workbook = open_workbook_auto(&result.file_path).expect("open workbook");
        let raw = workbook.worksheet_range("Datos RAW").expect("raw sheet");
        assert_eq!(raw.width(), 3);
        assert_eq!(cell_string(&raw, 0, 0).as_deref(), Some("nombre"));
        assert_eq!(cell_string(&raw, 0, 1).as_deref(), Some("telefono"));
        assert_eq!(cell_string(&raw, 0, 2).as_deref(), Some("estatus"));
        assert!(
            (0..raw.width())
                .all(|column| { cell_string(&raw, 0, column).as_deref() != Some("email") })
        );
    }

    #[test]
    fn test_export_report_raw_keeps_dates_and_identifiers_as_text() {
        let temp = tempfile::tempdir().expect("temp dir");
        let result = export_with(
            &temp,
            "nombre,telefono,proximo_contacto\nJuan,00123,2026-12-01\n",
            "raw_texto",
            false,
        )
        .expect("export report");

        let mut workbook = open_workbook_auto(&result.file_path).expect("open workbook");
        let raw = workbook.worksheet_range("Datos RAW").expect("raw sheet");
        assert_eq!(cell_string(&raw, 0, 0).as_deref(), Some("nombre"));
        assert_eq!(cell_string(&raw, 0, 1).as_deref(), Some("telefono"));
        assert_eq!(cell_string(&raw, 1, 1).as_deref(), Some("00123"));
        assert_eq!(cell_string(&raw, 1, 2).as_deref(), Some("2026-12-01"));
        assert!(matches!(raw.get((1, 2)), Some(Data::String(_))));
    }

    #[test]
    fn test_export_report_labels_blank_products_in_raw_and_metrics() {
        let temp = tempfile::tempdir().expect("temp dir");
        let result = export_with(
            &temp,
            "nombre,estatus,producto,valor_estimado\nAna,compra,,100\nLuis,nuevo,  ,\n",
            "producto_asignado",
            false,
        )
        .expect("export report");

        let mut workbook = open_workbook_auto(&result.file_path).expect("open workbook");
        let raw = workbook.worksheet_range("Datos RAW").expect("raw sheet");
        assert_eq!(
            cell_string(&raw, 1, 2).as_deref(),
            Some("Sin producto asignado")
        );
        assert_eq!(
            cell_string(&raw, 2, 2).as_deref(),
            Some("Sin producto asignado")
        );

        let summary = workbook.worksheet_range("Resumen").expect("summary sheet");
        let product_section = find_label_row(&summary, "Valor de cotización por producto", 0)
            .expect("product section");
        let missing = (product_section..summary.height())
            .find(|row| cell_string(&summary, *row, 0).as_deref() == Some("Sin producto asignado"))
            .expect("missing product row");
        assert_eq!(cell_number(&summary, missing, 1), Some(100.0));
        assert_eq!(cell_number(&summary, missing, 2), Some(1.0));
        assert_eq!(cell_number(&summary, missing, 3), Some(1.0));

        let commercial = workbook
            .worksheet_range("Análisis comercial")
            .expect("commercial sheet");
        assert!(find_label_row(&commercial, "Sin producto asignado", 0).is_some());
    }

    #[test]
    fn test_export_report_separates_follow_up_and_reference_dates() {
        let temp = tempfile::tempdir().expect("temp dir");
        let result = export_with(
            &temp,
            "nombre,estatus,fecha_creacion,proximo_contacto\n\
             Ana,nuevo,2026-01-01,2026-12-15\n\
             Pedro,nuevo,2026-01-02,\n\
             Luis,nuevo,2026-01-03,31/02/2026\n",
            "fechas_rol",
            false,
        )
        .expect("export report");

        let mut workbook = open_workbook_auto(&result.file_path).expect("open workbook");
        let follow_up = workbook
            .worksheet_range("Seguimiento")
            .expect("follow-up sheet");
        let header_row = find_label_row(&follow_up, "Nombre", 1).expect("name header");
        let header_at = |label: &str| {
            (0..follow_up.width())
                .find(|column| {
                    cell_string(&follow_up, header_row, *column).as_deref() == Some(label)
                })
                .unwrap_or_else(|| panic!("missing header {label}"))
        };
        let creation_column = header_at("Fecha de creación");
        let next_column = header_at("Próximo contacto");
        let earliest_column = header_at("Fecha más próxima");
        let status_column = header_at("Estado de fechas");

        let ana_row = find_label_row(&follow_up, "Ana", 1).expect("Ana row");
        assert!(matches!(
            follow_up.get((ana_row, next_column)),
            Some(Data::DateTime(_))
        ));
        assert!(matches!(
            follow_up.get((ana_row, earliest_column)),
            Some(Data::DateTime(_))
        ));
        assert_eq!(
            cell_string(&follow_up, ana_row, status_column).as_deref(),
            Some("Con fecha")
        );

        let pedro_row = find_label_row(&follow_up, "Pedro", 1).expect("Pedro row");
        assert!(matches!(
            follow_up.get((pedro_row, creation_column)),
            Some(Data::DateTime(_))
        ));
        assert_eq!(
            cell_string(&follow_up, pedro_row, earliest_column).as_deref(),
            Some("Sin fecha")
        );
        assert_eq!(
            cell_string(&follow_up, pedro_row, status_column).as_deref(),
            Some("Sin fecha")
        );

        let luis_row = find_label_row(&follow_up, "Luis", 1).expect("Luis row");
        assert_eq!(
            cell_string(&follow_up, luis_row, status_column).as_deref(),
            Some("Fecha inválida")
        );
    }

    #[test]
    fn test_export_report_date_status_counts_reconcile() {
        let temp = tempfile::tempdir().expect("temp dir");
        let result = export_with(
            &temp,
            "nombre,estatus,proximo_contacto\n\
             Ana,nuevo,2026-12-15\n\
             Pedro,nuevo,\n\
             Luis,nuevo,31/02/2026\n\
             Marta,compra,2026-12-20\n",
            "fechas_conteo",
            false,
        )
        .expect("export report");

        let mut workbook = open_workbook_auto(&result.file_path).expect("open workbook");
        let follow_up = workbook
            .worksheet_range("Seguimiento")
            .expect("follow-up sheet");
        let summary = (0..follow_up.height())
            .filter_map(|row| cell_string(&follow_up, row, 0))
            .find(|text| text.starts_with("Registros sin venta:"))
            .expect("follow-up summary");
        assert!(summary.contains("Con fecha: 1"));
        assert!(summary.contains("Fecha inválida: 1"));
        assert!(summary.contains("Sin fecha: 1"));
        assert!(summary.contains("Registros sin venta: 3"));
    }

    #[test]
    fn test_export_report_zero_records_uses_zero_percent_and_no_summary_charts() {
        let temp = tempfile::tempdir().expect("temp dir");
        let rules = CleaningRules {
            excluded_statuses: vec!["compra".to_string()],
            ..CleaningRules::default()
        };
        let result = export_with_rules(
            &temp,
            "nombre,estatus,prioridad,origen,medio\nJuan,compra,alta,whatsapp,campana\n",
            rules,
            "vacio",
            false,
        )
        .expect("export report");

        assert_eq!(result.total_records, 0);
        let mut workbook = open_workbook_auto(&result.file_path).expect("open workbook");
        assert_eq!(workbook.sheet_names().len(), 5);
        let summary = workbook.worksheet_range("Resumen").expect("summary sheet");
        let leads_row = find_label_row(&summary, "Total de leads", 0).expect("leads KPI");
        assert_eq!(cell_number(&summary, leads_row + 1, 0), Some(0.0));
        let rate_row = find_label_row(&summary, "Tasa de venta", 4).expect("rate KPI");
        assert_eq!(
            cell_string(&summary, rate_row + 1, 4).as_deref(),
            Some("Sin datos")
        );
        let total_header_row = find_label_row(&summary, "Total", 0).expect("total label");
        assert_eq!(cell_number(&summary, total_header_row, 1), Some(0.0));
        assert_eq!(cell_number(&summary, total_header_row, 2), Some(0.0));
        assert_eq!(chart_count(&result.file_path), 0);
    }

    #[test]
    fn test_export_report_chart_titles_match_requested_reports() {
        let temp = tempfile::tempdir().expect("temp dir");
        let result = export_with(&temp, SAMPLE_CSV, "graficas", false).expect("export report");

        let charts = chart_xml(&result.file_path).join("\n");
        assert!(charts.contains("Leads por estatus"));
        assert!(charts.contains("Leads por prioridad"));
        assert!(charts.contains("Leads por responsable"));
        assert!(charts.contains("Valor de cotización por estatus"));
        assert!(charts.contains("Valor de cotización por producto"));
        assert!(charts.contains("Origen por registros"));
        assert!(charts.contains("Medio por registros"));
        assert!(charts.contains("Ventas por producto"));
        assert!(charts.contains("<c:showPercent val=\"1\"/>"));
    }

    #[test]
    fn test_export_report_embeds_custom_title_in_xlsx_and_pdf() {
        let temp = tempfile::tempdir().expect("temp dir");
        let title = "Reporte de ventas de octubre";

        let xlsx = export_with_title(
            &temp,
            SAMPLE_CSV,
            "titulo_personalizado",
            title,
            ReportFormat::Xlsx,
        )
        .expect("export xlsx");
        let mut workbook = open_workbook_auto(&xlsx.file_path).expect("open workbook");
        let summary = workbook.worksheet_range("Resumen").expect("summary sheet");
        assert_eq!(cell_string(&summary, 0, 0).as_deref(), Some(title));
        assert!(
            zip_entry(&xlsx.file_path, "docProps/core.xml").contains(title),
            "workbook metadata keeps the title"
        );

        let pdf = export_with_title(
            &temp,
            SAMPLE_CSV,
            "titulo_personalizado",
            title,
            ReportFormat::Pdf,
        )
        .expect("export pdf");
        assert!(pdf_text(&pdf.file_path).contains(title));
    }

    #[test]
    fn test_export_report_rejects_an_overlong_title() {
        let temp = tempfile::tempdir().expect("temp dir");
        let error = export_with_title(
            &temp,
            SAMPLE_CSV,
            "titulo_largo",
            &"x".repeat(81),
            ReportFormat::Xlsx,
        )
        .expect_err("title too long");

        assert_eq!(error.code, ReportErrorCode::InvalidTitle);
        assert!(error.message.contains("80"));
    }

    #[test]
    fn test_export_report_without_estimated_value_omits_section_with_note() {
        let temp = tempfile::tempdir().expect("temp dir");
        let result = export_with(
            &temp,
            "nombre,estatus,prioridad,origen,medio,responsable\n\
             Juan,compra,alta,whatsapp,campana,Ana\n\
             Ana,nuevo,media,organico,referido,Luis\n",
            "sin_valor",
            false,
        )
        .expect("export report");

        let mut workbook = open_workbook_auto(&result.file_path).expect("open workbook");
        let summary = workbook.worksheet_range("Resumen").expect("summary sheet");
        let value_row =
            find_label_row(&summary, "Valor de cotización total", 6).expect("estimated KPI");
        assert_eq!(
            cell_string(&summary, value_row + 1, 6).as_deref(),
            Some("Sin columna")
        );
        assert!(
            (0..summary.height()).any(|row| {
                cell_string(&summary, row, 0)
                    .as_deref()
                    .is_some_and(|text| {
                        text.contains("No se detectó una columna de valor de cotización")
                    })
            }),
            "missing estimated-value note"
        );

        assert_eq!(chart_count(&result.file_path), 5);
        assert_eq!(chart_type_count(&result.file_path, "<c:pieChart>"), 3);
        assert_eq!(chart_type_count(&result.file_path, "<c:barChart>"), 2);
    }

    #[test]
    fn test_export_report_explains_valid_and_empty_values() {
        let temp = tempfile::tempdir().expect("temp dir");
        let result = export_with(
            &temp,
            "nombre,estatus,valor_estimado\nAna,compra,100\nLuis,nuevo,pendiente\nPedro,nuevo,\n",
            "valores_explicados",
            false,
        )
        .expect("export report");

        let mut workbook = open_workbook_auto(&result.file_path).expect("open workbook");
        let summary = workbook.worksheet_range("Resumen").expect("summary sheet");
        for text in [
            "Cómo interpretar los valores",
            "Valor de cotización reconocido: número interpretable que se incluye en la suma y el promedio.",
            "Lead sin valor de cotización: celda vacía o contenido no numérico; se cuenta en «Sin valor de cotización» y su aporte a la suma es 0.00.",
        ] {
            assert!(
                (0..summary.height())
                    .any(|row| cell_string(&summary, row, 0).as_deref() == Some(text)),
                "missing value explanation: {text}"
            );
        }
        assert!((0..summary.height()).all(|row| {
            cell_string(&summary, row, 0).is_none_or(|text| {
                !text.contains("Valor no reconocido") && !text.contains("«pendiente»")
            })
        }));

        let sum_row = find_label_row(&summary, "Valor estimado (suma de leads)", 0)
            .expect("estimated sum row");
        assert_eq!(cell_number(&summary, sum_row, 1), Some(100.0));
        assert_eq!(cell_number(&summary, sum_row, 2), Some(1.0));
        let average_row = find_label_row(&summary, "Promedio de valor estimado por cada lead", 0)
            .expect("estimated average row");
        assert_eq!(cell_number(&summary, average_row, 1), Some(100.0));
        let empty_row = find_label_row(&summary, "Leads sin valor de cotización", 0)
            .expect("empty estimated row");
        assert_eq!(cell_number(&summary, empty_row, 2), Some(2.0));
        assert!(
            find_label_row(&summary, "Promedio de valor por lead", 0).is_none(),
            "old average label must be gone"
        );
        assert!(
            find_label_row(&summary, "Suma de valores de los leads", 0).is_none(),
            "old sum label must be gone"
        );

        let guide = workbook
            .worksheet_range("Guía de lectura")
            .expect("guide sheet");
        for label in [
            "Valor de cotización reconocido",
            "Lead sin valor de cotización",
        ] {
            assert!(
                find_label_row(&guide, label, 0).is_some(),
                "missing guide row: {label}"
            );
        }
        assert!(find_label_row(&guide, "Valor no reconocido", 0).is_none());
    }

    #[test]
    fn test_export_report_keeps_every_agent_in_tables_and_hidden_filter() {
        let temp = tempfile::tempdir().expect("temp dir");
        let mut csv = String::from("nombre,estatus,valor_estimado,responsable\n");
        for index in 1..=12 {
            csv.push_str(&format!("Lead {index},nuevo,100,Agente {index:02}\n"));
        }

        let result = export_with(&temp, &csv, "muchos_agentes", false).expect("export report");

        let mut workbook = open_workbook_auto(&result.file_path).expect("open workbook");
        let commercial = workbook
            .worksheet_range("Análisis comercial")
            .expect("commercial sheet");
        for index in 1..=12 {
            let label = format!("Agente {index:02}");
            assert!(
                find_label_row(&commercial, &label, 0).is_some(),
                "missing agent {label} in table"
            );
        }

        let filter_base = workbook
            .worksheet_range("Base de filtro")
            .expect("filter base sheet");
        let agent_labels = (0..filter_base.height())
            .filter_map(|row| cell_string(&filter_base, row, 0))
            .filter(|label| label.starts_with("Agente "))
            .count();
        assert_eq!(agent_labels, 12);
        assert!(find_label_row(&filter_base, "Otras", 0).is_none());

        assert_eq!(chart_type_count(&result.file_path, "<c:pieChart>"), 2);
        assert_eq!(chart_type_count(&result.file_path, "<c:barChart>"), 1);
    }

    fn pdf_text(path: &str) -> String {
        let bytes = std::fs::read(path).expect("read pdf");
        assert!(bytes.starts_with(b"%PDF-"), "missing pdf signature");
        let mut warnings = Vec::new();
        let document = printpdf::PdfDocument::parse(
            &bytes,
            &printpdf::PdfParseOptions::default(),
            &mut warnings,
        )
        .expect("parse pdf");
        document
            .extract_text()
            .into_iter()
            .flatten()
            .collect::<Vec<String>>()
            .join("\n")
    }

    #[test]
    fn test_export_report_generates_readable_pdf_with_kpis_and_charts() {
        let temp = tempfile::tempdir().expect("temp dir");
        let result = export_with_format(&temp, SAMPLE_CSV, "reporte_ejecutivo", ReportFormat::Pdf)
            .expect("export pdf");

        assert_eq!(result.format, ReportFormat::Pdf);
        assert_eq!(result.file_name, "reporte_ejecutivo.pdf");
        assert!(std::path::Path::new(&result.file_path).exists());

        let text = pdf_text(&result.file_path);
        assert!(text.contains("Reporte comercial"));
        assert!(text.contains("Total de leads"));
        assert!(text.contains("Ventas realizadas"));
        assert!(text.contains("Tasa de venta"));
        assert!(text.contains("Valor de cotización"));
        assert!(text.contains("Leads por estatus"));
        assert!(text.contains("Leads por prioridad"));
        assert!(text.contains("Resumen por responsable"));
        assert!(text.contains("Detalle por responsable"));
        assert!(text.contains("Ana"));
        assert!(text.contains("Luis"));
        assert!(text.contains(
            "Leads: 3 · Ventas realizadas: 1 · Tasa de venta: 33.3% · Participación: 75.0%"
        ));
        assert!(text.contains(
            "Leads: 1 · Ventas realizadas: 0 · Tasa de venta: 0.0% · Participación: 25.0%"
        ));
        assert!(text.contains("Sin ventas realizadas registradas para este responsable"));
        assert!(text.contains("Producto"));
        assert!(text.contains("Origen"));
        assert!(text.contains("Medio"));
        assert!(text.contains("Valor de cotización por estatus"));
        assert!(text.contains("Valor de cotización por producto"));
        assert!(text.contains("Valor estimado (suma de leads)"));
        assert!(text.contains("Promedio de valor estimado por cada lead"));
        assert!(text.contains("Cómo interpretar los valores"));
        assert!(text.contains("Glosario de indicadores"));
        assert!(text.contains("Valor de cotización reconocido"));
        assert!(text.contains("Lead sin valor de cotización"));
        assert!(!text.contains("Valor no reconocido"));
        assert!(text.contains("Página 1 de"));
        assert!(text.contains("Generado localmente"));
        assert!(!text.contains("juan@example.com"));
        assert!(!text.contains("00123"));
        assert!(!text.contains("Datos RAW"));
    }

    #[test]
    fn test_export_report_pdf_labels_blank_products_and_agent_rates() {
        let temp = tempfile::tempdir().expect("temp dir");
        let result = export_with_format(
            &temp,
            "nombre,estatus,producto,valor_estimado,responsable\nAna,compra,,100,Ana\nLuis,nuevo,  ,,Luis\n",
            "producto_pdf",
            ReportFormat::Pdf,
        )
        .expect("export pdf");

        let text = pdf_text(&result.file_path);
        assert!(text.contains("Sin producto asignado"));
        assert!(text.contains("Tasa de venta"));
        assert!(text.contains("Leads: 1 · Ventas realizadas: 1 · Tasa de venta: 100.0%"));
        assert!(text.contains("Leads: 1 · Ventas realizadas: 0 · Tasa de venta: 0.0%"));
        assert!(!text.contains("Valor no reconocido"));
        assert!(!text.contains("No reconocido"));
    }

    #[test]
    fn test_export_report_pdf_omits_optional_sections_with_notes() {
        let temp = tempfile::tempdir().expect("temp dir");
        let result = export_with_format(
            &temp,
            "nombre,estatus,prioridad\nAna,compra,alta\nLuis,nuevo,media\n",
            "sin_opcionales",
            ReportFormat::Pdf,
        )
        .expect("export pdf");

        let text = pdf_text(&result.file_path);
        assert!(text.contains("No se detectó una columna de valor de cotización"));
        assert!(text.contains("No se detectó la columna de responsable"));
        assert!(text.contains("Sin columna"));
        assert!(!text.contains("Leads:"));
        assert!(!text.contains("Producto"));
    }

    #[test]
    fn test_export_report_pdf_many_responsibles_paginates_without_panicking() {
        let temp = tempfile::tempdir().expect("temp dir");
        let mut csv = String::from("nombre,estatus,prioridad,origen,medio,producto,responsable\n");
        for index in 1..=15 {
            csv.push_str(&format!(
                "Lead {index},compra,alta,whatsapp,campana,Plan {index},Agente {index:02}\n"
            ));
        }

        let result = export_with_format(&temp, &csv, "muchos_responsables", ReportFormat::Pdf)
            .expect("export pdf");
        let text = pdf_text(&result.file_path);

        assert!(text.contains("Resumen por responsable"));
        assert!(text.contains("Detalle por responsable"));
        assert!(text.contains("Agente 01"));
        assert!(text.contains("Agente 15"));
        assert!(text.contains("Página 1 de"));
        assert!(!text.contains("Lead 1,"));
    }

    #[test]
    fn test_export_report_pdf_zero_records_is_valid_and_explicit() {
        let temp = tempfile::tempdir().expect("temp dir");
        let rules = CleaningRules {
            excluded_statuses: vec!["compra".to_string()],
            ..CleaningRules::default()
        };
        let result = export_with_rules_and_format(
            &temp,
            "nombre,estatus,prioridad\nJuan,compra,alta\n",
            rules,
            "pdf_vacio",
            false,
            ReportFormat::Pdf,
        )
        .expect("export pdf");

        let text = pdf_text(&result.file_path);
        assert!(text.contains("No hay registros incluidos"));
        assert!(!text.contains("Valor de cotización por estatus"));
    }

    #[test]
    fn test_export_report_pdf_refuses_overwrite_and_preserves_extension() {
        let temp = tempfile::tempdir().expect("temp dir");
        let first =
            export_with_format(&temp, SAMPLE_CSV, "reporte", ReportFormat::Pdf).expect("first pdf");

        let error = export_with_format(&temp, SAMPLE_CSV, "reporte", ReportFormat::Pdf)
            .expect_err("collision");
        assert_eq!(error.code, ReportErrorCode::FileExists);
        assert_eq!(error.suggested_name.as_deref(), Some("reporte (1).pdf"));

        let replaced = export_with_rules_and_format(
            &temp,
            SAMPLE_CSV,
            CleaningRules::default(),
            "reporte",
            true,
            ReportFormat::Pdf,
        )
        .expect("overwrite pdf");
        assert_eq!(replaced.file_path, first.file_path);
        assert!(std::path::Path::new(&replaced.file_path).exists());
    }

    #[test]
    fn test_export_report_pdf_accepts_multibyte_names_and_duplicate_extensions() {
        let temp = tempfile::tempdir().expect("temp dir");
        let result = export_with_format(&temp, SAMPLE_CSV, "áéíóú.pdf", ReportFormat::Pdf)
            .expect("export pdf");

        assert_eq!(result.file_name, "áéíóú.pdf");
        assert!(std::path::Path::new(&result.file_path).exists());
    }

    #[test]
    fn test_export_report_empty_csv_fails_without_panicking() {
        let temp = tempfile::tempdir().expect("temp dir");
        let error = export_with(&temp, "", "vacio_total", false).expect_err("empty csv");
        assert_eq!(error.code, ReportErrorCode::ReadFailed);
    }

    #[test]
    fn test_export_report_accepts_multibyte_output_names() {
        let temp = tempfile::tempdir().expect("temp dir");
        let result = export_with(&temp, SAMPLE_CSV, "áéíóú", false).expect("export report");
        assert_eq!(result.file_name, "áéíóú.xlsx");
        assert!(std::path::Path::new(&result.file_path).exists());
    }

    #[test]
    fn test_export_report_disambiguates_repeated_date_headers() {
        let temp = tempfile::tempdir().expect("temp dir");
        let result = export_with(
            &temp,
            "nombre,estatus,fecha de seguimiento,fecha seguimiento\n\
             Ana,nuevo,2026-12-01,2026-12-02\n",
            "fechas_duplicadas",
            false,
        )
        .expect("export report");

        let mut workbook = open_workbook_auto(&result.file_path).expect("open workbook");
        let follow_up = workbook
            .worksheet_range("Seguimiento")
            .expect("follow-up sheet");
        let header_row = find_label_row(&follow_up, "Nombre", 1).expect("name header");
        let headers: Vec<String> = (0..follow_up.width())
            .filter_map(|column| cell_string(&follow_up, header_row, column))
            .collect();

        assert_eq!(
            headers
                .iter()
                .filter(|header| header.as_str() == "Fecha de seguimiento")
                .count(),
            1
        );
        assert!(headers.iter().any(|header| header == "fecha seguimiento"));
    }

    #[test]
    fn test_export_report_duplicate_raw_headers_use_autofilter_fallback() {
        let temp = tempfile::tempdir().expect("temp dir");
        let result = export_with(
            &temp,
            "nombre,telefono,nombre\nJuan,00123,Duplicado\n",
            "encabezados_duplicados",
            false,
        )
        .expect("export report");

        let mut workbook = open_workbook_auto(&result.file_path).expect("open workbook");
        let raw = workbook.worksheet_range("Datos RAW").expect("raw sheet");
        assert_eq!(raw.width(), 3);
        assert_eq!(cell_string(&raw, 0, 0).as_deref(), Some("nombre"));
        assert_eq!(cell_string(&raw, 0, 1).as_deref(), Some("telefono"));
        assert_eq!(cell_string(&raw, 0, 2).as_deref(), Some("nombre"));
        assert_eq!(cell_string(&raw, 1, 1).as_deref(), Some("00123"));

        let raw_sheet = zip_entry(&result.file_path, "xl/worksheets/sheet4.xml");
        assert!(raw_sheet.contains("<autoFilter"));
    }

    #[test]
    fn test_export_report_batch_keeps_files_independent_and_visible() {
        let temp = tempfile::tempdir().expect("temp dir");
        let first = export_with(&temp, "nombre,estatus\nAna,compra\n", "lote_enero", false)
            .expect("first batch export");
        let second = export_with(
            &temp,
            "nombre,estatus\nLuis,nuevo\nPedro,compra\n",
            "lote_febrero",
            false,
        )
        .expect("second batch export");

        assert_eq!(first.total_records, 1);
        assert_eq!(second.total_records, 2);
        assert!(Path::new(&first.file_path).exists());
        assert!(Path::new(&second.file_path).exists());
        assert_ne!(first.file_path, second.file_path);

        let original_bytes = std::fs::read(&first.file_path).expect("read first report");

        let error = export_with(&temp, "nombre,estatus\nMarta,nuevo\n", "lote_enero", false)
            .expect_err("batch collision");
        assert_eq!(error.code, ReportErrorCode::FileExists);
        assert_eq!(error.suggested_name.as_deref(), Some("lote_enero (1).xlsx"));

        let alternative = export_with(
            &temp,
            "nombre,estatus\nMarta,nuevo\n",
            "lote_enero (1)",
            false,
        )
        .expect("alternative batch export");
        assert!(Path::new(&alternative.file_path).exists());
        assert_eq!(
            std::fs::read(&first.file_path).expect("read first report again"),
            original_bytes
        );
    }

    #[test]
    fn test_export_report_follow_up_marks_invalid_dates_and_excludes_conversions() {
        let temp = tempfile::tempdir().expect("temp dir");
        let result = export_with(
            &temp,
            "nombre,estatus,proximo_contacto\nAna,nuevo,31/02/2026\nPedro,compra,2026-12-01\n",
            "fechas",
            false,
        )
        .expect("export report");

        let mut workbook = open_workbook_auto(&result.file_path).expect("open workbook");
        let follow_up = workbook
            .worksheet_range("Seguimiento")
            .expect("follow-up sheet");
        let header_row = find_label_row(&follow_up, "Nombre", 1).expect("name header");
        let date_status_column = (0..follow_up.width())
            .find(|column| {
                cell_string(&follow_up, header_row, *column).as_deref() == Some("Estado de fechas")
            })
            .expect("date status column");
        let ana_row = find_label_row(&follow_up, "Ana", 1).expect("Ana row");
        assert_eq!(
            cell_string(&follow_up, ana_row, date_status_column).as_deref(),
            Some("Fecha inválida")
        );
        assert!(find_label_row(&follow_up, "Pedro", 1).is_none());
    }

    #[test]
    fn test_export_report_writes_filters_and_frozen_panes() {
        let temp = tempfile::tempdir().expect("temp dir");
        let result = export_with(&temp, SAMPLE_CSV, "estructura", false).expect("export report");

        let raw_sheet = zip_entry(&result.file_path, "xl/worksheets/sheet4.xml");
        assert!(raw_sheet.contains("<pane"));
        let raw_table = zip_entry(&result.file_path, "xl/tables/table1.xml");
        assert!(raw_table.contains("<autoFilter"));

        let follow_up_sheet = zip_entry(&result.file_path, "xl/worksheets/sheet3.xml");
        assert!(follow_up_sheet.contains("<autoFilter"));
        assert!(follow_up_sheet.contains("ySplit=\"5\""));
    }

    fn write_csv(content: &str) -> NamedTempFile {
        let mut file = NamedTempFile::with_suffix(".csv").expect("create temp csv");
        file.write_all(content.as_bytes()).expect("write temp csv");
        file
    }

    #[test]
    fn test_analyze_csv_returns_cleaning_and_metrics() {
        let file = write_csv(
            "nombre,estatus,prioridad,origen,medio,responsable,producto,valor_estimado\n\
             Juan,compra,alta,whatsapp,campana,Ana,Plan A,100\n\
             Ana,nuevo,alta,organico,referido,Luis,Plan B,200\n\
             Pedro,sin respuesta,baja,web,campana,Ana,Plan A,\n",
        );
        let categories = seeded_categories();

        let result = analyze_csv_with_categories(
            &file.path().to_string_lossy(),
            CleaningRules::default(),
            None,
            &categories,
        )
        .expect("analysis");

        assert_eq!(result.cleaning.total_rows, 3);
        assert_eq!(result.cleaning.kept_rows, 3);
        assert_eq!(result.metrics.total_records, 3);
        assert_eq!(result.metrics.conversion_records, 1);
        assert!(
            (result.metrics.conversion_rate.expect("rate") - 33.333_333_333_333_33).abs() < 1e-9
        );

        let ana = result
            .metrics
            .conversions_by_responsible
            .as_ref()
            .expect("responsible cross")
            .iter()
            .find(|group| group.label == "Ana")
            .expect("Ana group");
        assert_eq!(ana.total, 2);
        assert_eq!(ana.conversions, 1);

        let plan_a = result
            .metrics
            .conversions_by_product
            .as_ref()
            .expect("product cross")
            .iter()
            .find(|group| group.label == "Plan A")
            .expect("Plan A group");
        assert_eq!(plan_a.total, 2);
        assert_eq!(plan_a.conversions, 1);

        let estimated = result.metrics.estimated_value.expect("estimated value");
        assert_eq!(estimated.valid_count, 2);
        assert_eq!(estimated.empty_count, 1);
    }

    #[test]
    fn test_analyze_csv_reconciles_cleaning_with_metrics() {
        let file = write_csv(
            "nombre;estatus;prioridad;origen;medio;responsable;producto;valor_estimado\n\
             Juan;compra;alta;whatsapp;campana;Ana;Plan A;100\n\
             ;;;;;;;\n\
             Pedro;sin respuesta;baja;web;campana;Ana;Plan A;200\n",
        );
        let categories = seeded_categories();

        let rules = CleaningRules {
            exclude_empty_rows: true,
            excluded_statuses: vec!["sin respuesta".into()],
            ..Default::default()
        };

        let result =
            analyze_csv_with_categories(&file.path().to_string_lossy(), rules, None, &categories)
                .expect("analysis");

        assert_eq!(result.cleaning.total_rows, 3);
        assert_eq!(result.cleaning.excluded_by_empty, 1);
        assert_eq!(result.cleaning.excluded_by_status, 1);
        assert_eq!(result.cleaning.kept_rows, 1);
        assert_eq!(result.metrics.total_records, 1);
        assert_eq!(result.metrics.conversion_records, 1);
        assert!(
            result
                .cleaning
                .warnings
                .iter()
                .any(|warning| warning.contains("Delimitador detectado"))
        );
    }

    #[test]
    fn test_analysis_result_serializes_with_camel_case_contract() {
        let file = write_csv(
            "estatus,prioridad,origen,medio,responsable,producto,valor_estimado\n\
             compra,alta,whatsapp,campana,Ana,Plan A,100\n",
        );
        let result = analyze_csv_with_categories(
            &file.path().to_string_lossy(),
            CleaningRules::default(),
            None,
            &seeded_categories(),
        )
        .expect("analysis");

        let json = serde_json::to_value(&result).expect("serialize analysis");
        assert!(json.get("cleaning").is_some());
        let metrics = json.get("metrics").expect("metrics object");
        assert!(metrics.get("totalRecords").is_some());
        assert!(metrics.get("conversionRecords").is_some());
        assert!(metrics.get("conversionRate").is_some());
        assert!(metrics.get("detectedColumns").is_some());
        assert!(metrics.get("estimatedValue").is_some());
        assert!(
            metrics
                .get("status")
                .and_then(|status| status.get("buckets"))
                .and_then(|buckets| buckets.get(0))
                .and_then(|bucket| bucket.get("colorHex"))
                .is_some()
        );
    }

    #[test]
    fn test_analyze_csv_missing_file_fails() {
        let error = analyze_csv_with_categories(
            "/ruta/que/no/existe.csv",
            CleaningRules::default(),
            None,
            &seeded_categories(),
        )
        .expect_err("missing file should fail");

        assert!(error.contains("no existe"));
    }
}
