use crate::domain::normalization::{normalize_display, normalize_header, normalize_key};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const SUMMARY_SHEET: &str = "Resumen";
pub const COMMERCIAL_SHEET: &str = "Análisis comercial";
pub const FOLLOW_UP_SHEET: &str = "Seguimiento";
pub const RAW_SHEET: &str = "Datos RAW";
pub const GUIDE_SHEET: &str = "Guía de lectura";

pub const MISSING_STATUS_LABEL: &str = "Sin estatus";
pub const MISSING_LABEL: &str = "Sin dato";
pub const UNCATALOGUED_LABEL: &str = "Sin catalogar";

/// Title embedded in the generated report when the user leaves the field empty.
pub const DEFAULT_REPORT_TITLE: &str = "Reporte comercial";
/// Maximum number of characters accepted for the optional report title.
pub const MAX_REPORT_TITLE_CHARS: usize = 80;

const MAX_FILE_STEM_CHARS: usize = 100;
const MAX_ALTERNATIVE_ATTEMPTS: usize = 9999;

const NAME_ALIASES: &[&str] = &[
    "nombre",
    "nombre del cliente",
    "nombre cliente",
    "cliente",
    "lead",
];
const PHONE_ALIASES: &[&str] = &["telefono", "celular", "whatsapp", "phone", "movil"];
const EMAIL_ALIASES: &[&str] = &["email", "e mail", "mail", "correo", "correo electronico"];
const RESPONSIBLE_ALIASES: &[&str] = &["responsable", "vendedor", "asesor", "agente", "ejecutivo"];

/// Normalized aliases for columns that represent a follow-up date.
///
/// The tuple keeps a friendly label for the Excel header. Comparison uses
/// [`normalize_header`], so accents, separators and casing do not matter.
const FOLLOW_UP_DATE_ALIASES: &[(&str, &str)] = &[
    ("fecha de seguimiento", "Fecha de seguimiento"),
    ("fecha seguimiento", "Fecha de seguimiento"),
    ("proximo contacto", "Próximo contacto"),
    ("proxima llamada", "Próxima llamada"),
    ("fecha de contacto", "Fecha de contacto"),
    ("fecha contacto", "Fecha de contacto"),
    ("ultimo contacto", "Último contacto"),
    ("fecha ultimo contacto", "Último contacto"),
];

/// Normalized aliases for dates that describe the record, not a follow-up.
///
/// These columns are shown as informative dates, but they never feed the
/// "next follow-up" ordering because that would invent a commercial promise.
const REFERENCE_DATE_ALIASES: &[(&str, &str)] = &[
    ("fecha de creacion", "Fecha de creación"),
    ("fecha creacion", "Fecha de creación"),
    ("fecha de alta", "Fecha de alta"),
    ("fecha alta", "Fecha de alta"),
    ("fecha de registro", "Fecha de registro"),
    ("fecha registro", "Fecha de registro"),
    ("fecha", "Fecha"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReportErrorCode {
    FileExists,
    InvalidName,
    InvalidTitle,
    FolderNotWritable,
    ReadFailed,
    WriteFailed,
}

/// Serializable error returned by `export_report`.
///
/// Tauri sends the serialized struct to the frontend, which uses `code` to
/// decide between an actionable message and the overwrite dialog.
#[derive(Debug, Clone, Serialize, thiserror::Error)]
#[error("{message}")]
#[serde(rename_all = "camelCase")]
pub struct ReportError {
    pub code: ReportErrorCode,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggested_name: Option<String>,
}

impl ReportError {
    pub fn file_exists(file_name: &str, suggested_name: String) -> Self {
        Self {
            code: ReportErrorCode::FileExists,
            message: format!(
                "Ya existe un archivo llamado «{file_name}» en la carpeta de exportación. Elige si deseas reemplazarlo o guardar el reporte como «{suggested_name}»."
            ),
            suggested_name: Some(suggested_name),
        }
    }

    pub fn invalid_name(message: impl Into<String>) -> Self {
        Self {
            code: ReportErrorCode::InvalidName,
            message: message.into(),
            suggested_name: None,
        }
    }

    pub fn invalid_title(message: impl Into<String>) -> Self {
        Self {
            code: ReportErrorCode::InvalidTitle,
            message: message.into(),
            suggested_name: None,
        }
    }

    pub fn folder_not_writable(message: impl Into<String>) -> Self {
        Self {
            code: ReportErrorCode::FolderNotWritable,
            message: message.into(),
            suggested_name: None,
        }
    }

    pub fn read_failed(message: impl Into<String>) -> Self {
        Self {
            code: ReportErrorCode::ReadFailed,
            message: message.into(),
            suggested_name: None,
        }
    }

    pub fn write_failed(message: impl Into<String>) -> Self {
        Self {
            code: ReportErrorCode::WriteFailed,
            message: message.into(),
            suggested_name: None,
        }
    }
}

/// Output format chosen for one export run.
///
/// Serialized as `"xlsx"` or `"pdf"` so the frontend contract stays explicit.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReportFormat {
    /// Full workbook with Resumen, Análisis comercial, Seguimiento and Datos RAW.
    #[default]
    Xlsx,
    /// Executive aggregate report without RAW rows or contact details.
    Pdf,
}

impl ReportFormat {
    pub fn extension(self) -> &'static str {
        match self {
            ReportFormat::Xlsx => "xlsx",
            ReportFormat::Pdf => "pdf",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            ReportFormat::Xlsx => "Excel",
            ReportFormat::Pdf => "PDF",
        }
    }

    /// Maps a stored extension back to the format. Unknown values are treated
    /// as XLSX so an old or manually edited row never breaks the library.
    pub fn from_extension(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "pdf" => ReportFormat::Pdf,
            _ => ReportFormat::Xlsx,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportReportResult {
    pub file_path: String,
    pub file_name: String,
    pub folder: String,
    pub format: ReportFormat,
    pub total_records: usize,
    pub conversion_records: usize,
    pub warnings: Vec<String>,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateRole {
    /// A date explicitly meant for the next contact/follow-up.
    FollowUp,
    /// A creation, registration or generic date used only for context.
    Reference,
}

impl DateRole {
    pub fn is_follow_up(self) -> bool {
        matches!(self, DateRole::FollowUp)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DateColumn {
    pub index: usize,
    pub header: String,
    pub label: &'static str,
    pub role: DateRole,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ContactColumns {
    pub name: Option<usize>,
    pub phone: Option<usize>,
    pub email: Option<usize>,
    pub responsible: Option<usize>,
}

/// Splits a known report extension from a file name.
///
/// Both `.xlsx` and `.pdf` are recognized regardless of the chosen format, so
/// writing "reporte.pdf" while Excel is selected does not produce
/// "reporte.pdf.xlsx".
fn split_report_extension(value: &str) -> (&str, &'static str) {
    let bytes = value.as_bytes();
    if bytes.len() >= 5 && bytes[bytes.len() - 5..].eq_ignore_ascii_case(b".xlsx") {
        (&value[..value.len() - 5], "xlsx")
    } else if bytes.len() >= 4 && bytes[bytes.len() - 4..].eq_ignore_ascii_case(b".pdf") {
        (&value[..value.len() - 4], "pdf")
    } else {
        (value, "xlsx")
    }
}

/// Removes an optional `.xlsx` or `.pdf` suffix without changing the rest.
fn strip_report_extension(value: &str) -> &str {
    split_report_extension(value).0
}

fn is_reserved_windows_name(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    matches!(
        upper.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

/// Normalizes a user-supplied report name and appends the chosen extension.
pub fn normalize_output_name(raw: &str, format: ReportFormat) -> Result<String, ReportError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ReportError::invalid_name(
            "Escribe un nombre para el archivo del reporte antes de exportar.",
        ));
    }

    let without_extension = strip_report_extension(trimmed);
    let mut sanitized = String::with_capacity(without_extension.len());
    for character in without_extension.chars() {
        if character.is_control()
            || matches!(
                character,
                '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*'
            )
        {
            sanitized.push('_');
        } else {
            sanitized.push(character);
        }
    }

    let mut stem = normalize_display(&sanitized)
        .trim_matches([' ', '.'])
        .to_string();

    if stem.is_empty() {
        return Err(ReportError::invalid_name(
            "El nombre del archivo no contiene caracteres válidos. Usa letras, números, guiones o guiones bajos.",
        ));
    }

    if stem.chars().count() > MAX_FILE_STEM_CHARS {
        stem = stem.chars().take(MAX_FILE_STEM_CHARS).collect();
        stem = stem.trim_end_matches([' ', '.']).to_string();
    }

    if stem.is_empty() {
        return Err(ReportError::invalid_name(
            "El nombre del archivo no contiene caracteres válidos. Usa letras, números, guiones o guiones bajos.",
        ));
    }

    if is_reserved_windows_name(&stem) {
        stem = format!("_{stem}");
    }

    Ok(format!("{stem}.{}", format.extension()))
}

/// Normalizes the optional title embedded in the generated report.
///
/// An empty or whitespace-only value means "use the default title". Control
/// characters are replaced with spaces and repeated whitespace is collapsed so
/// the title can be safely written to the workbook and PDF metadata.
pub fn normalize_report_title(raw: Option<&str>) -> Result<Option<String>, ReportError> {
    let Some(raw) = raw else {
        return Ok(None);
    };

    let sanitized: String = raw
        .chars()
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .collect();
    let normalized = normalize_display(&sanitized);

    if normalized.is_empty() {
        return Ok(None);
    }

    if normalized.chars().count() > MAX_REPORT_TITLE_CHARS {
        return Err(ReportError::invalid_title(format!(
            "El título del reporte no puede superar los {MAX_REPORT_TITLE_CHARS} caracteres. Acórtalo y vuelve a intentarlo."
        )));
    }

    Ok(Some(normalized))
}

/// Builds the numbered alternative offered when the target file already exists.
///
/// The original extension is preserved; names without a known extension keep
/// the historical `.xlsx` fallback.
pub fn alternative_name(file_name: &str, index: usize) -> String {
    let (stem, extension) = split_report_extension(file_name);
    format!("{stem} ({index}).{extension}")
}

/// Resolves the final path, refusing to overwrite unless the caller confirmed it.
///
/// When the file exists and `overwrite` is false, the error carries the first
/// free numbered alternative so the UI can offer it directly.
pub fn resolve_target_path(
    folder: &Path,
    file_name: &str,
    overwrite: bool,
) -> Result<PathBuf, ReportError> {
    let target = folder.join(file_name);
    if overwrite || !target.exists() {
        return Ok(target);
    }

    for index in 1..=MAX_ALTERNATIVE_ATTEMPTS {
        let candidate = alternative_name(file_name, index);
        if !folder.join(&candidate).exists() {
            return Err(ReportError::file_exists(file_name, candidate));
        }
    }

    Err(ReportError::file_exists(
        file_name,
        alternative_name(file_name, MAX_ALTERNATIVE_ATTEMPTS + 1),
    ))
}

fn detect_column(headers: &[String], aliases: &[&str]) -> Option<usize> {
    headers.iter().position(|header| {
        let key = normalize_header(header);
        aliases.iter().any(|alias| *alias == key)
    })
}

/// Finds the contact and responsible columns without assuming they exist.
pub fn detect_contact_columns(headers: &[String]) -> ContactColumns {
    ContactColumns {
        name: detect_column(headers, NAME_ALIASES),
        phone: detect_column(headers, PHONE_ALIASES),
        email: detect_column(headers, EMAIL_ALIASES),
        responsible: detect_column(headers, RESPONSIBLE_ALIASES),
    }
}

/// Detects date columns by normalized header alias and assigns a role.
///
/// Follow-up aliases are used for ordering the Seguimiento sheet. Creation,
/// registration and generic dates are reference columns only.
pub fn detect_date_columns(headers: &[String]) -> Vec<DateColumn> {
    let mut columns = Vec::new();

    for (index, header) in headers.iter().enumerate() {
        let key = normalize_header(header);

        if let Some((_, label)) = FOLLOW_UP_DATE_ALIASES
            .iter()
            .find(|(alias, _)| *alias == key)
        {
            columns.push(DateColumn {
                index,
                header: header.clone(),
                label,
                role: DateRole::FollowUp,
            });
            continue;
        }

        if let Some((_, label)) = REFERENCE_DATE_ALIASES
            .iter()
            .find(|(alias, _)| *alias == key)
        {
            columns.push(DateColumn {
                index,
                header: header.clone(),
                label,
                role: DateRole::Reference,
            });
        }
    }

    columns
}

/// Follow-up date columns only, in CSV order.
pub fn follow_up_date_columns(columns: &[DateColumn]) -> Vec<&DateColumn> {
    columns
        .iter()
        .filter(|column| column.role.is_follow_up())
        .collect()
}

/// Resolves the label shown for a raw dimension value in detail sheets.
pub fn dimension_label<'a>(
    breakdown: &'a crate::domain::metrics::DimensionBreakdown,
    raw_value: &str,
    missing_label: &'a str,
) -> &'a str {
    use crate::domain::metrics::BucketKind;

    let trimmed = raw_value.trim();
    if trimmed.is_empty() {
        return breakdown
            .buckets
            .iter()
            .find(|bucket| bucket.kind == BucketKind::Missing)
            .map(|bucket| bucket.label.as_str())
            .unwrap_or(missing_label);
    }

    let key = normalize_key(trimmed);
    breakdown
        .buckets
        .iter()
        .find(|bucket| bucket.kind == BucketKind::Category && bucket.key == key)
        .or_else(|| {
            breakdown
                .buckets
                .iter()
                .find(|bucket| bucket.kind == BucketKind::Uncatalogued)
        })
        .map(|bucket| bucket.label.as_str())
        .unwrap_or(UNCATALOGUED_LABEL)
}

/// Finds the category bucket that represents a raw dimension value.
pub fn dimension_bucket<'a>(
    breakdown: &'a crate::domain::metrics::DimensionBreakdown,
    raw_value: &str,
) -> Option<&'a crate::domain::metrics::CategoryCount> {
    use crate::domain::metrics::BucketKind;

    let trimmed = raw_value.trim();
    if trimmed.is_empty() {
        return breakdown
            .buckets
            .iter()
            .find(|bucket| bucket.kind == BucketKind::Missing);
    }

    let key = normalize_key(trimmed);
    breakdown
        .buckets
        .iter()
        .find(|bucket| bucket.kind == BucketKind::Category && bucket.key == key)
        .or_else(|| {
            breakdown
                .buckets
                .iter()
                .find(|bucket| bucket.kind == BucketKind::Uncatalogued)
        })
}

/// Earliest and latest parsed date across the detected date columns.
pub fn date_range(
    rows: &[Vec<String>],
    date_columns: &[DateColumn],
) -> Option<(NaiveDate, NaiveDate)> {
    let mut range: Option<(NaiveDate, NaiveDate)> = None;

    for row in rows {
        for column in date_columns {
            let Some(value) = row.get(column.index) else {
                continue;
            };
            let Some(date) = parse_date(value) else {
                continue;
            };
            range = Some(match range {
                Some((start, end)) => (start.min(date), end.max(date)),
                None => (date, date),
            });
        }
    }

    range
}

/// Parses a date using the same flexible parser as the cleaning rules.
pub fn parse_date(value: &str) -> Option<NaiveDate> {
    crate::domain::cleaning::parse_flexible_date(value)
}

/// Formats a date for `es-MX` detail views.
pub fn format_date(date: NaiveDate) -> String {
    date.format("%d/%m/%Y").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_output_name_appends_extension_and_strips_it_once() {
        assert_eq!(
            normalize_output_name("reporte_clientes", ReportFormat::Xlsx).unwrap(),
            "reporte_clientes.xlsx"
        );
        assert_eq!(
            normalize_output_name("reporte_clientes.XLSX", ReportFormat::Xlsx).unwrap(),
            "reporte_clientes.xlsx"
        );
        assert_eq!(
            normalize_output_name("  reporte  ", ReportFormat::Xlsx).unwrap(),
            "reporte.xlsx"
        );
    }

    #[test]
    fn normalize_output_name_uses_the_selected_format_extension() {
        assert_eq!(
            normalize_output_name("reporte_clientes", ReportFormat::Pdf).unwrap(),
            "reporte_clientes.pdf"
        );
        assert_eq!(
            normalize_output_name("reporte_clientes.PDF", ReportFormat::Pdf).unwrap(),
            "reporte_clientes.pdf"
        );
        // A stale extension from the other format is replaced, not duplicated.
        assert_eq!(
            normalize_output_name("reporte_clientes.xlsx", ReportFormat::Pdf).unwrap(),
            "reporte_clientes.pdf"
        );
        assert_eq!(
            normalize_output_name("reporte_clientes.pdf", ReportFormat::Xlsx).unwrap(),
            "reporte_clientes.xlsx"
        );
    }

    #[test]
    fn normalize_report_title_defaults_empty_values() {
        assert_eq!(normalize_report_title(None).unwrap(), None);
        assert_eq!(normalize_report_title(Some("")).unwrap(), None);
        assert_eq!(normalize_report_title(Some("   ")).unwrap(), None);
        assert_eq!(normalize_report_title(Some("\t\n")).unwrap(), None);
    }

    #[test]
    fn normalize_report_title_collapses_spaces_and_control_characters() {
        assert_eq!(
            normalize_report_title(Some("  Reporte   de\tventas\n2026  ")).unwrap(),
            Some("Reporte de ventas 2026".to_string())
        );
    }

    #[test]
    fn normalize_report_title_accepts_the_maximum_length() {
        let title = "á".repeat(MAX_REPORT_TITLE_CHARS);
        assert_eq!(
            normalize_report_title(Some(&title)).unwrap(),
            Some(title.clone())
        );
    }

    #[test]
    fn normalize_report_title_rejects_long_titles_with_actionable_error() {
        let title = "a".repeat(MAX_REPORT_TITLE_CHARS + 1);
        let error = normalize_report_title(Some(&title)).expect_err("title too long");
        assert_eq!(error.code, ReportErrorCode::InvalidTitle);
        assert!(error.message.contains("80 caracteres"));
        assert!(error.suggested_name.is_none());
    }

    #[test]
    fn alternative_name_preserves_pdf_extension() {
        assert_eq!(alternative_name("reporte.pdf", 1), "reporte (1).pdf");
        assert_eq!(
            alternative_name("reporte (1).pdf", 2),
            "reporte (1) (2).pdf"
        );
    }

    #[test]
    fn normalize_output_name_replaces_forbidden_characters() {
        let normalized =
            normalize_output_name("reporte: ventas/2026*?", ReportFormat::Xlsx).unwrap();
        assert_eq!(normalized, "reporte_ ventas_2026__.xlsx");
    }

    #[test]
    fn normalize_output_name_rejects_empty_names() {
        assert!(normalize_output_name("   ", ReportFormat::Xlsx).is_err());
        assert!(normalize_output_name(".xlsx", ReportFormat::Xlsx).is_err());
        assert!(normalize_output_name("...", ReportFormat::Xlsx).is_err());
    }

    #[test]
    fn normalize_output_name_handles_multibyte_characters() {
        assert_eq!(
            normalize_output_name("áéíóú", ReportFormat::Xlsx).unwrap(),
            "áéíóú.xlsx"
        );
        assert_eq!(
            normalize_output_name("ñññ", ReportFormat::Xlsx).unwrap(),
            "ñññ.xlsx"
        );
    }

    #[test]
    fn normalize_output_name_handles_reserved_windows_names() {
        assert_eq!(
            normalize_output_name("CON", ReportFormat::Xlsx).unwrap(),
            "_CON.xlsx"
        );
    }

    #[test]
    fn normalize_output_name_trims_trailing_dots_after_truncation() {
        let long_name = format!("{}...", "a".repeat(98));
        let normalized = normalize_output_name(&long_name, ReportFormat::Xlsx).expect("long name");
        assert_eq!(normalized, format!("{}.xlsx", "a".repeat(98)));
        assert!(normalized.chars().count() <= 104);
    }

    #[test]
    fn alternative_name_numbers_the_stem() {
        assert_eq!(alternative_name("reporte.xlsx", 1), "reporte (1).xlsx");
        assert_eq!(alternative_name("reporte", 2), "reporte (2).xlsx");
    }

    #[test]
    fn resolve_target_path_returns_target_when_missing() {
        let temp = tempfile::tempdir().expect("temp dir");
        let target = resolve_target_path(temp.path(), "reporte.xlsx", false).expect("target");
        assert_eq!(target, temp.path().join("reporte.xlsx"));
    }

    #[test]
    fn resolve_target_path_errors_with_first_free_alternative() {
        let temp = tempfile::tempdir().expect("temp dir");
        std::fs::write(temp.path().join("reporte.xlsx"), b"existing").expect("seed file");
        std::fs::write(temp.path().join("reporte (1).xlsx"), b"existing").expect("seed file");

        let error = resolve_target_path(temp.path(), "reporte.xlsx", false).expect_err("collision");
        assert_eq!(error.code, ReportErrorCode::FileExists);
        assert_eq!(error.suggested_name.as_deref(), Some("reporte (2).xlsx"));
    }

    #[test]
    fn resolve_target_path_allows_overwrite_when_confirmed() {
        let temp = tempfile::tempdir().expect("temp dir");
        std::fs::write(temp.path().join("reporte.xlsx"), b"existing").expect("seed file");

        let target = resolve_target_path(temp.path(), "reporte.xlsx", true).expect("target");
        assert_eq!(target, temp.path().join("reporte.xlsx"));
    }

    #[test]
    fn detect_date_columns_matches_accents_and_separators() {
        let headers = vec![
            "Nombre".to_string(),
            "Próximo_contacto".to_string(),
            "fecha de seguimiento".to_string(),
            "Fecha creación".to_string(),
            "Estatus".to_string(),
        ];
        let columns = detect_date_columns(&headers);
        assert_eq!(columns.len(), 3);
        assert_eq!(columns[0].index, 1);
        assert_eq!(columns[0].label, "Próximo contacto");
        assert_eq!(columns[0].role, DateRole::FollowUp);
        assert_eq!(columns[1].label, "Fecha de seguimiento");
        assert_eq!(columns[1].role, DateRole::FollowUp);
        assert_eq!(columns[2].label, "Fecha de creación");
        assert_eq!(columns[2].role, DateRole::Reference);
    }

    #[test]
    fn follow_up_date_columns_ignores_creation_and_registration_dates() {
        let headers = vec![
            "fecha_creacion".to_string(),
            "proximo_contacto".to_string(),
            "fecha de registro".to_string(),
            "ultimo_contacto".to_string(),
        ];
        let columns = detect_date_columns(&headers);
        let follow_ups = follow_up_date_columns(&columns);

        assert_eq!(follow_ups.len(), 2);
        assert_eq!(follow_ups[0].label, "Próximo contacto");
        assert_eq!(follow_ups[1].label, "Último contacto");
    }

    #[test]
    fn detect_contact_columns_is_case_and_accent_insensitive() {
        let headers = vec![
            "Nombre del cliente".to_string(),
            "Teléfono".to_string(),
            "Correo electrónico".to_string(),
            "Asesor".to_string(),
        ];
        let columns = detect_contact_columns(&headers);
        assert_eq!(columns.name, Some(0));
        assert_eq!(columns.phone, Some(1));
        assert_eq!(columns.email, Some(2));
        assert_eq!(columns.responsible, Some(3));
    }

    #[test]
    fn date_range_ignores_invalid_and_missing_values() {
        let rows = vec![
            vec!["2026-01-10".into()],
            vec!["".into()],
            vec!["31/12/2026".into()],
            vec!["no es fecha".into()],
        ];
        let columns = vec![DateColumn {
            index: 0,
            header: "Fecha".into(),
            label: "Fecha",
            role: DateRole::Reference,
        }];
        let (start, end) = date_range(&rows, &columns).expect("range");
        assert_eq!(start, NaiveDate::from_ymd_opt(2026, 1, 10).unwrap());
        assert_eq!(end, NaiveDate::from_ymd_opt(2026, 12, 31).unwrap());
    }
}
