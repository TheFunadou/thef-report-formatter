use crate::domain::cleaning::CleaningSummary;
use crate::domain::metrics::ReportMetrics;

/// Everything the report writers need. Borrowed to avoid copying full CSV rows.
///
/// Both the XLSX and PDF writers consume the same cleaned rows, metrics and
/// category configuration so the two output formats can never disagree about
/// totals, labels or colors.
pub struct ReportData<'a> {
    pub source_file_name: &'a str,
    pub generated_at: &'a str,
    /// User-facing title embedded in the workbook/PDF and its metadata.
    pub report_title: &'a str,
    pub metrics: &'a ReportMetrics,
    pub cleaning: &'a CleaningSummary,
    pub headers: &'a [String],
    pub rows: &'a [Vec<String>],
}
