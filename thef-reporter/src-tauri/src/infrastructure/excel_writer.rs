use crate::domain::metrics::{
    DimensionBreakdown, GroupBreakdown, GroupCount, ReportMetrics, ResponsibleDetail,
    share_of_total,
};
use crate::domain::normalization::normalize_header;
use crate::domain::report::{
    COMMERCIAL_SHEET, DateColumn, FOLLOW_UP_SHEET, GUIDE_SHEET, MISSING_LABEL,
    MISSING_STATUS_LABEL, RAW_SHEET, ReportError, SUMMARY_SHEET, date_range,
    detect_contact_columns, detect_date_columns, dimension_bucket, dimension_label, parse_date,
};
use crate::domain::report_data::ReportData;
use crate::domain::report_guide::{
    EMPTY_VALUE_NOTE, INVALID_VALUE_NOTE, ReportGuideFormat, VALID_VALUE_NOTE, build_report_guide,
    quoted_samples,
};
use chrono::NaiveDate;
use rust_xlsxwriter::{
    Chart, ChartDataLabel, ChartDataLabelPosition, ChartFormat, ChartLegendPosition,
    ChartSolidFill, ChartType, Color, ConditionalFormatFormula, DataValidation,
    DataValidationErrorStyle, DocProperties, Format, FormatAlign, FormatBorder, Formula, Table,
    TableColumn, Workbook, Worksheet, XlsxError,
};
use std::collections::HashSet;

const SIGNAL_COLOR: u32 = 0x14624C;
const INK_COLOR: u32 = 0x0F172A;
const MUTED_COLOR: u32 = 0x64748B;
const NEUTRAL_FILL: u32 = 0x9CA3AF;
const WARNING_COLOR: u32 = 0x92400E;
const DANGER_COLOR: u32 = 0xB91C1C;
const CHART_WIDTH: u32 = 430;
const CHART_HEIGHT: u32 = 250;
const FILTER_SHEET: &str = "Base de filtro";
const SELECTOR_ROW: u32 = 5;
const SELECTOR_COL: u16 = 1;
const ALL_RESPONSIBLES: &str = "Todos";

enum KpiValue<'a> {
    Number(f64),
    Text(&'a str),
    Formula { formula: String, cached: String },
}

/// One KPI tile: label, value, fill color and Excel number format.
type KpiTile<'a> = (&'a str, KpiValue<'a>, u32, &'a str);

/// Deterministic categorical palette for charts whose categories are not
/// configured with colors (agents/responsibles).
const AGENT_PALETTE: [u32; 10] = [
    0x14624C, 0x0E7490, 0x7C3AED, 0xC2410C, 0xB45309, 0xBE123C, 0x4D7C0F, 0x1D4ED8, 0x9333EA,
    0x0F766E,
];

impl From<XlsxError> for ReportError {
    fn from(error: XlsxError) -> Self {
        ReportError::write_failed(format!("No se pudo generar el libro XLSX: {error}"))
    }
}

/// Builds the full workbook in memory so the command can write it atomically.
pub fn build_report(data: &ReportData<'_>) -> Result<Vec<u8>, ReportError> {
    let filter = FilterContext::from_metrics(data.metrics);

    let mut workbook = Workbook::new();
    workbook.set_properties(&DocProperties::new().set_title(data.report_title));
    write_summary(&mut workbook, data, filter.as_ref())?;
    write_commercial_analysis(&mut workbook, data, filter.as_ref())?;
    write_follow_up(&mut workbook, data)?;
    write_raw_data(&mut workbook, data)?;
    write_reading_guide(&mut workbook, data.metrics)?;

    // The hidden filter sheet is added last so the visible sheet order stays
    // Resumen, Análisis comercial, Seguimiento, Datos RAW and Guía de lectura.
    // It only exists when the CSV has a responsible column with rows.
    if let Some(filter) = &filter {
        write_filter_sheet(&mut workbook, data.metrics, filter)?;
        let last_row = filter.layout.last_data_row + 1;
        workbook.define_name(
            "ListaResponsables",
            &format!("='{FILTER_SHEET}'!$A$2:$A${last_row}"),
        )?;
        workbook.define_name(
            "ResponsableSeleccionado",
            &format!(
                "='{SUMMARY_SHEET}'!${}${}",
                column_name(SELECTOR_COL),
                SELECTOR_ROW + 1
            ),
        )?;
    }

    Ok(workbook.save_to_buffer()?)
}

struct FilterContext {
    layout: FilterLayout,
}

impl FilterContext {
    fn from_metrics(metrics: &ReportMetrics) -> Option<Self> {
        let details = metrics.responsible_details.as_ref()?;
        if details.is_empty() {
            return None;
        }

        let layout = FilterLayout::new(metrics, details)?;
        Some(Self { layout })
    }
}

/// Column layout of the hidden aggregate sheet. Every dimension keeps the same
/// order as the visible tables so formulas can reference a column by index.
struct FilterLayout {
    responsible_col: u16,
    leads_col: u16,
    conversions_col: u16,
    estimated_sum_col: u16,
    estimated_valid_col: u16,
    estimated_empty_col: u16,
    estimated_invalid_col: u16,
    status_cols: Vec<u16>,
    priority_cols: Vec<u16>,
    priority_conversion_cols: Vec<u16>,
    source_cols: Vec<u16>,
    source_conversion_cols: Vec<u16>,
    medium_cols: Vec<u16>,
    medium_conversion_cols: Vec<u16>,
    product_cols: Vec<u16>,
    product_conversion_cols: Vec<u16>,
    estimated_status_sum_cols: Vec<u16>,
    estimated_status_valid_cols: Vec<u16>,
    estimated_status_empty_cols: Vec<u16>,
    estimated_status_invalid_cols: Vec<u16>,
    estimated_product_sum_cols: Vec<u16>,
    estimated_product_valid_cols: Vec<u16>,
    estimated_product_empty_cols: Vec<u16>,
    estimated_product_invalid_cols: Vec<u16>,
    last_column: u16,
    /// Zero-based row index of the last responsible row on the hidden sheet.
    last_data_row: u32,
}

fn allocate_columns(start: &mut u16, count: usize) -> Vec<u16> {
    let first = *start;
    *start += count as u16;
    (0..count as u16).map(|offset| first + offset).collect()
}

impl FilterLayout {
    fn new(metrics: &ReportMetrics, details: &[ResponsibleDetail]) -> Option<Self> {
        let first_detail = details.first()?;
        let mut col = 0u16;

        let responsible_col = allocate_columns(&mut col, 1)[0];
        let leads_col = allocate_columns(&mut col, 1)[0];
        let conversions_col = allocate_columns(&mut col, 1)[0];
        let estimated_sum_col = allocate_columns(&mut col, 1)[0];
        let estimated_valid_col = allocate_columns(&mut col, 1)[0];
        let estimated_empty_col = allocate_columns(&mut col, 1)[0];
        let estimated_invalid_col = allocate_columns(&mut col, 1)[0];

        let status_cols = allocate_columns(&mut col, metrics.status.buckets.len());
        let priority_cols = allocate_columns(&mut col, metrics.priority.buckets.len());
        let priority_conversion_cols = allocate_columns(&mut col, metrics.priority.buckets.len());
        let source_cols = allocate_columns(&mut col, metrics.source.buckets.len());
        let source_conversion_cols = allocate_columns(&mut col, metrics.source.buckets.len());
        let medium_cols = allocate_columns(&mut col, metrics.medium.buckets.len());
        let medium_conversion_cols = allocate_columns(&mut col, metrics.medium.buckets.len());
        let product_cols = allocate_columns(&mut col, first_detail.product.len());
        let product_conversion_cols = allocate_columns(&mut col, first_detail.product.len());

        let estimated_status_count = metrics
            .estimated_value_by_status
            .as_ref()
            .map(Vec::len)
            .unwrap_or(0);
        let estimated_status_sum_cols = allocate_columns(&mut col, estimated_status_count);
        let estimated_status_valid_cols = allocate_columns(&mut col, estimated_status_count);
        let estimated_status_empty_cols = allocate_columns(&mut col, estimated_status_count);
        let estimated_status_invalid_cols = allocate_columns(&mut col, estimated_status_count);

        let estimated_product_count = metrics
            .estimated_value_by_product
            .as_ref()
            .map(Vec::len)
            .unwrap_or(0);
        let estimated_product_sum_cols = allocate_columns(&mut col, estimated_product_count);
        let estimated_product_valid_cols = allocate_columns(&mut col, estimated_product_count);
        let estimated_product_empty_cols = allocate_columns(&mut col, estimated_product_count);
        let estimated_product_invalid_cols = allocate_columns(&mut col, estimated_product_count);

        Some(Self {
            responsible_col,
            leads_col,
            conversions_col,
            estimated_sum_col,
            estimated_valid_col,
            estimated_empty_col,
            estimated_invalid_col,
            status_cols,
            priority_cols,
            priority_conversion_cols,
            source_cols,
            source_conversion_cols,
            medium_cols,
            medium_conversion_cols,
            product_cols,
            product_conversion_cols,
            estimated_status_sum_cols,
            estimated_status_valid_cols,
            estimated_status_empty_cols,
            estimated_status_invalid_cols,
            estimated_product_sum_cols,
            estimated_product_valid_cols,
            estimated_product_empty_cols,
            estimated_product_invalid_cols,
            last_column: col.saturating_sub(1),
            last_data_row: details.len() as u32 + 1,
        })
    }

    fn range(&self, col: u16) -> String {
        format!(
            "'{FILTER_SHEET}'!${}$2:${}${}",
            column_name(col),
            column_name(col),
            self.last_data_row + 1
        )
    }

    fn sumif(&self, col: u16) -> String {
        format!(
            "SUMIF({},ResponsableSeleccionado,{})",
            self.range(self.responsible_col),
            self.range(col)
        )
    }

    fn sumif_by_row(&self, col: u16, row: u32) -> String {
        format!(
            "SUMIF({},$A{},{})",
            self.range(self.responsible_col),
            row + 1,
            self.range(col)
        )
    }
}

fn column_name(col: u16) -> String {
    let mut name = String::new();
    let mut value = col as u32 + 1;
    while value > 0 {
        let remainder = ((value - 1) % 26) as u8;
        name.insert(0, char::from(b'A' + remainder));
        value = (value - 1) / 26;
    }
    name
}

fn write_formula_cell(
    worksheet: &mut Worksheet,
    row: u32,
    col: u16,
    formula: &str,
    cached: &str,
    format: &Format,
) -> Result<(), XlsxError> {
    worksheet.write_formula_with_format(
        row,
        col,
        Formula::new(formula).set_result(cached),
        format,
    )?;
    Ok(())
}

fn write_filter_sheet(
    workbook: &mut Workbook,
    metrics: &ReportMetrics,
    filter: &FilterContext,
) -> Result<(), ReportError> {
    let worksheet = workbook.add_worksheet();
    worksheet.set_name(FILTER_SHEET)?;
    let layout = &filter.layout;
    let details = metrics.responsible_details.as_deref().unwrap_or_default();

    let mut headers = vec![String::new(); layout.last_column as usize + 1];
    headers[layout.responsible_col as usize] = "Responsable".to_string();
    headers[layout.leads_col as usize] = "Leads".to_string();
    headers[layout.conversions_col as usize] = "Ventas realizadas".to_string();
    headers[layout.estimated_sum_col as usize] = "Valor de cotización".to_string();
    headers[layout.estimated_valid_col as usize] = "Con valor de cotización".to_string();
    headers[layout.estimated_empty_col as usize] = "Sin valor de cotización".to_string();
    headers[layout.estimated_invalid_col as usize] = "Valor no reconocido".to_string();

    for (index, bucket) in metrics.status.buckets.iter().enumerate() {
        headers[layout.status_cols[index] as usize] = format!("Estatus · {}", bucket.label);
    }
    for (index, bucket) in metrics.priority.buckets.iter().enumerate() {
        headers[layout.priority_cols[index] as usize] = format!("Prioridad · {}", bucket.label);
        headers[layout.priority_conversion_cols[index] as usize] =
            format!("Ventas prioridad · {}", bucket.label);
    }
    for (index, bucket) in metrics.source.buckets.iter().enumerate() {
        headers[layout.source_cols[index] as usize] = format!("Origen · {}", bucket.label);
        headers[layout.source_conversion_cols[index] as usize] =
            format!("Ventas origen · {}", bucket.label);
    }
    for (index, bucket) in metrics.medium.buckets.iter().enumerate() {
        headers[layout.medium_cols[index] as usize] = format!("Medio · {}", bucket.label);
        headers[layout.medium_conversion_cols[index] as usize] =
            format!("Ventas medio · {}", bucket.label);
    }
    if let Some(first) = details.first() {
        for (index, product) in first.product.iter().enumerate() {
            headers[layout.product_cols[index] as usize] = format!("Producto · {}", product.label);
            headers[layout.product_conversion_cols[index] as usize] =
                format!("Ventas producto · {}", product.label);
        }
    }
    if let Some(groups) = metrics.estimated_value_by_status.as_ref() {
        for (index, group) in groups.iter().enumerate() {
            headers[layout.estimated_status_sum_cols[index] as usize] =
                format!("Valor de cotización · {}", group.label);
            headers[layout.estimated_status_valid_cols[index] as usize] =
                format!("Con valor de cotización · {}", group.label);
            headers[layout.estimated_status_empty_cols[index] as usize] =
                format!("Sin valor de cotización · {}", group.label);
            headers[layout.estimated_status_invalid_cols[index] as usize] =
                format!("Valor no reconocido · {}", group.label);
        }
    }
    if let Some(groups) = metrics.estimated_value_by_product.as_ref() {
        for (index, group) in groups.iter().enumerate() {
            headers[layout.estimated_product_sum_cols[index] as usize] =
                format!("Valor de cotización producto · {}", group.label);
            headers[layout.estimated_product_valid_cols[index] as usize] =
                format!("Con valor de cotización producto · {}", group.label);
            headers[layout.estimated_product_empty_cols[index] as usize] =
                format!("Sin valor de cotización producto · {}", group.label);
            headers[layout.estimated_product_invalid_cols[index] as usize] =
                format!("Valor no reconocido producto · {}", group.label);
        }
    }

    for (index, header) in headers.iter().enumerate() {
        worksheet.write_string_with_format(0, index as u16, header, &header_format())?;
    }

    let mut totals = vec![0.0f64; layout.last_column as usize + 1];
    let mut rows: Vec<(String, Vec<f64>)> = Vec::with_capacity(details.len());
    for detail in details {
        let values = responsible_row_values(detail, metrics, layout);
        for (index, value) in values.iter().enumerate() {
            totals[index] += value;
        }
        rows.push((detail.label.clone(), values));
    }

    // Write the aggregate row right after the headers so the sheet is stored
    // in row order and Excel/calamine always see the same layout.
    worksheet.write_string_with_format(
        1,
        layout.responsible_col,
        ALL_RESPONSIBLES,
        &total_format(),
    )?;
    for (index, value) in totals.iter().enumerate() {
        if index != layout.responsible_col as usize {
            worksheet.write_number_with_format(1, index as u16, *value, &count_format())?;
        }
    }

    for (row, (label, values)) in rows.iter().enumerate() {
        let excel_row = row as u32 + 2;
        worksheet.write_string(excel_row, layout.responsible_col, label)?;
        for (index, value) in values.iter().enumerate() {
            if index != layout.responsible_col as usize {
                worksheet.write_number(excel_row, index as u16, *value)?;
            }
        }
    }

    worksheet.set_hidden(true);
    Ok(())
}

fn responsible_row_values(
    detail: &ResponsibleDetail,
    metrics: &ReportMetrics,
    layout: &FilterLayout,
) -> Vec<f64> {
    let mut values = vec![0.0f64; layout.last_column as usize + 1];
    values[layout.leads_col as usize] = detail.total as f64;
    values[layout.conversions_col as usize] = detail.conversions as f64;

    if let Some(estimated) = &detail.estimated_value {
        values[layout.estimated_sum_col as usize] = estimated.sum.unwrap_or(0.0);
        values[layout.estimated_valid_col as usize] = estimated.valid_count as f64;
        values[layout.estimated_empty_col as usize] = estimated.empty_count as f64;
        values[layout.estimated_invalid_col as usize] = estimated.invalid_count as f64;
    }

    for (index, bucket) in detail.status.iter().enumerate() {
        if let Some(column) = layout.status_cols.get(index) {
            values[*column as usize] = bucket.total as f64;
        }
    }
    for (index, bucket) in detail.priority.iter().enumerate() {
        if let Some(column) = layout.priority_cols.get(index) {
            values[*column as usize] = bucket.total as f64;
        }
        if let Some(column) = layout.priority_conversion_cols.get(index) {
            values[*column as usize] = bucket.conversions as f64;
        }
    }
    for (index, bucket) in detail.source.iter().enumerate() {
        if let Some(column) = layout.source_cols.get(index) {
            values[*column as usize] = bucket.total as f64;
        }
        if let Some(column) = layout.source_conversion_cols.get(index) {
            values[*column as usize] = bucket.conversions as f64;
        }
    }
    for (index, bucket) in detail.medium.iter().enumerate() {
        if let Some(column) = layout.medium_cols.get(index) {
            values[*column as usize] = bucket.total as f64;
        }
        if let Some(column) = layout.medium_conversion_cols.get(index) {
            values[*column as usize] = bucket.conversions as f64;
        }
    }
    for (index, bucket) in detail.product.iter().enumerate() {
        if let Some(column) = layout.product_cols.get(index) {
            values[*column as usize] = bucket.total as f64;
        }
        if let Some(column) = layout.product_conversion_cols.get(index) {
            values[*column as usize] = bucket.conversions as f64;
        }
    }

    if let Some(groups) = metrics.estimated_value_by_status.as_ref() {
        for (index, group) in groups.iter().enumerate() {
            let Some(entry) = detail
                .estimated_by_status
                .iter()
                .find(|entry| entry.label == group.label)
            else {
                continue;
            };
            values[layout.estimated_status_sum_cols[index] as usize] = entry.sum.unwrap_or(0.0);
            values[layout.estimated_status_valid_cols[index] as usize] = entry.valid_count as f64;
            values[layout.estimated_status_empty_cols[index] as usize] = entry.empty_count as f64;
            values[layout.estimated_status_invalid_cols[index] as usize] =
                entry.invalid_count as f64;
        }
    }

    if let Some(groups) = metrics.estimated_value_by_product.as_ref() {
        for (index, group) in groups.iter().enumerate() {
            let Some(entry) = detail
                .estimated_by_product
                .iter()
                .find(|entry| entry.key == group.key)
            else {
                continue;
            };
            values[layout.estimated_product_sum_cols[index] as usize] = entry.sum.unwrap_or(0.0);
            values[layout.estimated_product_valid_cols[index] as usize] = entry.valid_count as f64;
            values[layout.estimated_product_empty_cols[index] as usize] = entry.empty_count as f64;
            values[layout.estimated_product_invalid_cols[index] as usize] =
                entry.invalid_count as f64;
        }
    }

    values
}

fn parse_hex_color(hex: &str) -> Color {
    let cleaned = hex.trim().trim_start_matches('#');
    if cleaned.len() == 6
        && let Ok(value) = u32::from_str_radix(cleaned, 16)
    {
        return Color::RGB(value);
    }
    Color::RGB(NEUTRAL_FILL)
}

fn text_color_for(hex: &str) -> Color {
    let cleaned = hex.trim().trim_start_matches('#');
    if cleaned.len() != 6 {
        return Color::RGB(0xFFFFFF);
    }
    let Ok(value) = u32::from_str_radix(cleaned, 16) else {
        return Color::RGB(0xFFFFFF);
    };
    let red = ((value >> 16) & 0xFF) as f64;
    let green = ((value >> 8) & 0xFF) as f64;
    let blue = (value & 0xFF) as f64;
    let luminance = 0.299 * red + 0.587 * green + 0.114 * blue;
    if luminance > 150.0 {
        Color::RGB(0x111827)
    } else {
        Color::RGB(0xFFFFFF)
    }
}

fn title_format() -> Format {
    Format::new()
        .set_bold()
        .set_font_size(16.0)
        .set_font_color(Color::RGB(INK_COLOR))
}

fn section_format() -> Format {
    Format::new()
        .set_bold()
        .set_font_size(12.0)
        .set_font_color(Color::RGB(SIGNAL_COLOR))
}

fn note_format() -> Format {
    Format::new()
        .set_font_size(10.0)
        .set_font_color(Color::RGB(MUTED_COLOR))
}

fn header_format() -> Format {
    Format::new()
        .set_bold()
        .set_font_size(10.0)
        .set_font_color(Color::RGB(0xFFFFFF))
        .set_background_color(Color::RGB(SIGNAL_COLOR))
        .set_align(FormatAlign::Center)
        .set_border(FormatBorder::Thin)
}

fn total_format() -> Format {
    Format::new()
        .set_bold()
        .set_font_size(10.0)
        .set_font_color(Color::RGB(INK_COLOR))
        .set_background_color(Color::RGB(0xE2E8F0))
        .set_border(FormatBorder::Thin)
}

fn count_format() -> Format {
    Format::new().set_num_format("#,##0")
}

fn percent_format() -> Format {
    Format::new().set_num_format("0.0%")
}

fn decimal_format() -> Format {
    Format::new().set_num_format("#,##0.00")
}

fn date_format() -> Format {
    Format::new()
        .set_num_format("dd/mm/yyyy")
        .set_align(FormatAlign::Center)
}

fn category_format(color_hex: &str) -> Format {
    Format::new()
        .set_background_color(parse_hex_color(color_hex))
        .set_font_color(text_color_for(color_hex))
        .set_bold()
        .set_border(FormatBorder::Thin)
}

fn guide_concept_format() -> Format {
    Format::new()
        .set_bold()
        .set_font_size(10.0)
        .set_font_color(Color::RGB(INK_COLOR))
        .set_background_color(Color::RGB(0xF1F5F9))
        .set_text_wrap()
        .set_border(FormatBorder::Thin)
}

fn guide_text_format() -> Format {
    Format::new()
        .set_font_size(10.0)
        .set_font_color(Color::RGB(INK_COLOR))
        .set_text_wrap()
        .set_border(FormatBorder::Thin)
}

fn warning_format() -> Format {
    Format::new()
        .set_font_size(10.0)
        .set_font_color(Color::RGB(WARNING_COLOR))
        .set_background_color(Color::RGB(0xFFF7ED))
}

fn danger_format() -> Format {
    Format::new()
        .set_font_size(10.0)
        .set_font_color(Color::RGB(DANGER_COLOR))
}

fn value_data_label() -> ChartDataLabel {
    let mut label = ChartDataLabel::new();
    label.show_value();
    label
}

#[allow(clippy::too_many_arguments)]
fn bar_chart(
    title: &str,
    series_name: &str,
    sheet: &str,
    first_row: u32,
    last_row: u32,
    category_col: u16,
    value_col: u16,
    colors: &[Color],
) -> Chart {
    let mut chart = Chart::new(ChartType::Bar);
    chart.title().set_name(title);
    let series = chart
        .add_series()
        .set_name(series_name)
        .set_categories((sheet, first_row, category_col, last_row, category_col))
        .set_values((sheet, first_row, value_col, last_row, value_col))
        .set_data_label(&value_data_label());

    if colors.is_empty() {
        series.set_format(
            ChartFormat::new()
                .set_solid_fill(ChartSolidFill::new().set_color(Color::RGB(SIGNAL_COLOR))),
        );
    } else {
        series.set_point_colors(colors);
    }

    chart.legend().set_hidden();
    chart.x_axis().set_major_gridlines(true);
    chart.set_width(CHART_WIDTH).set_height(CHART_HEIGHT);
    chart
}

#[allow(clippy::too_many_arguments)]
fn pie_chart(
    title: &str,
    sheet: &str,
    first_row: u32,
    last_row: u32,
    category_col: u16,
    value_col: u16,
    colors: &[Color],
) -> Chart {
    let mut labels = ChartDataLabel::new();
    labels.show_percentage();
    labels.set_position(ChartDataLabelPosition::OutsideEnd);

    let mut chart = Chart::new(ChartType::Pie);
    chart.title().set_name(title);
    chart
        .add_series()
        .set_name("Registros")
        .set_categories((sheet, first_row, category_col, last_row, category_col))
        .set_values((sheet, first_row, value_col, last_row, value_col))
        .set_point_colors(colors)
        .set_data_label(&labels);
    chart.legend().set_position(ChartLegendPosition::Right);
    chart.set_width(CHART_WIDTH).set_height(CHART_HEIGHT);
    chart
}

fn kpi_label_format(fill: u32) -> Format {
    Format::new()
        .set_bold()
        .set_font_size(9.0)
        .set_font_color(Color::RGB(MUTED_COLOR))
        .set_background_color(Color::RGB(fill))
        .set_border(FormatBorder::Thin)
        .set_align(FormatAlign::Left)
        .set_align(FormatAlign::VerticalCenter)
}

fn kpi_value_format(fill: u32, number_format: &str) -> Format {
    Format::new()
        .set_bold()
        .set_font_size(18.0)
        .set_font_color(Color::RGB(INK_COLOR))
        .set_background_color(Color::RGB(fill))
        .set_border(FormatBorder::Thin)
        .set_align(FormatAlign::Left)
        .set_align(FormatAlign::VerticalCenter)
        .set_num_format(number_format)
}

#[allow(clippy::too_many_arguments)]
fn write_kpi_tile(
    worksheet: &mut Worksheet,
    row: u32,
    first_col: u16,
    last_col: u16,
    label: &str,
    value: KpiValue<'_>,
    fill: u32,
    number_format: &str,
) -> Result<(), XlsxError> {
    worksheet.merge_range(
        row,
        first_col,
        row,
        last_col,
        label,
        &kpi_label_format(fill),
    )?;
    worksheet.merge_range(
        row + 1,
        first_col,
        row + 1,
        last_col,
        "",
        &kpi_value_format(fill, number_format),
    )?;

    match value {
        KpiValue::Number(value) => {
            worksheet.write_number_with_format(
                row + 1,
                first_col,
                value,
                &kpi_value_format(fill, number_format),
            )?;
        }
        KpiValue::Text(text) => {
            worksheet.write_string_with_format(
                row + 1,
                first_col,
                text,
                &kpi_value_format(fill, number_format),
            )?;
        }
        KpiValue::Formula { formula, cached } => {
            write_formula_cell(
                worksheet,
                row + 1,
                first_col,
                &formula,
                &cached,
                &kpi_value_format(fill, number_format),
            )?;
        }
    }

    Ok(())
}

fn write_header_row(
    worksheet: &mut Worksheet,
    row: u32,
    headers: &[&str],
) -> Result<(), XlsxError> {
    for (index, header) in headers.iter().enumerate() {
        worksheet.write_string_with_format(row, index as u16, *header, &header_format())?;
    }
    Ok(())
}

fn write_wrapped_header_row(
    worksheet: &mut Worksheet,
    row: u32,
    headers: &[&str],
) -> Result<(), XlsxError> {
    let format = header_format().set_text_wrap();
    for (index, header) in headers.iter().enumerate() {
        worksheet.write_string_with_format(row, index as u16, *header, &format)?;
    }
    worksheet.set_row_height(row, 30.0)?;
    Ok(())
}

fn selector_format() -> Format {
    Format::new()
        .set_bold()
        .set_font_size(12.0)
        .set_font_color(Color::RGB(INK_COLOR))
        .set_background_color(Color::RGB(0xFFFBEB))
        .set_border(FormatBorder::Thin)
        .set_align(FormatAlign::VerticalCenter)
}

fn write_summary(
    workbook: &mut Workbook,
    data: &ReportData<'_>,
    filter: Option<&FilterContext>,
) -> Result<(), ReportError> {
    let worksheet = workbook.add_worksheet();
    worksheet.set_name(SUMMARY_SHEET)?;
    worksheet.set_tab_color(Color::RGB(SIGNAL_COLOR));
    worksheet.set_column_width(0, 24.0)?;
    worksheet.set_column_range_width(1, 7, 14.0)?;

    let date_columns = detect_date_columns(data.headers);
    let period = date_range(data.rows, &date_columns);

    let mut row = 0u32;
    worksheet.merge_range(row, 0, row, 7, data.report_title, &title_format())?;
    row += 1;
    worksheet.merge_range(
        row,
        0,
        row,
        7,
        &format!("Archivo fuente: {}", data.source_file_name),
        &note_format(),
    )?;
    row += 1;
    worksheet.merge_range(
        row,
        0,
        row,
        7,
        &format!("Generado: {}", data.generated_at),
        &note_format(),
    )?;
    row += 1;
    let period_text = match period {
        Some((start, end)) => format!(
            "Periodo detectado: {} a {}",
            start.format("%d/%m/%Y"),
            end.format("%d/%m/%Y")
        ),
        None => "Periodo detectado: sin fechas reconocidas en el CSV".to_string(),
    };
    worksheet.merge_range(row, 0, row, 7, &period_text, &note_format())?;
    row += 1;
    worksheet.merge_range(
        row,
        0,
        row,
        7,
        "Consulta la hoja «Guía de lectura» para el significado de cada indicador y valor.",
        &note_format(),
    )?;
    row += 1;

    if filter.is_some() {
        worksheet.write_string_with_format(
            SELECTOR_ROW,
            0,
            "Filtrar por responsable",
            &section_format(),
        )?;
        worksheet.write_string_with_format(
            SELECTOR_ROW,
            SELECTOR_COL,
            ALL_RESPONSIBLES,
            &selector_format(),
        )?;
        let validation = DataValidation::new()
            .allow_list_formula(Formula::new("=ListaResponsables"))
            .set_input_title("Filtrar reporte")?
            .set_input_message("Elige Todos o un responsable")?
            .set_error_title("Responsable no válido")?
            .set_error_message("Selecciona una opción de la lista")?
            .set_error_style(DataValidationErrorStyle::Stop);
        worksheet.add_data_validation(
            SELECTOR_ROW,
            SELECTOR_COL,
            SELECTOR_ROW,
            SELECTOR_COL,
            &validation,
        )?;
        worksheet.merge_range(
            SELECTOR_ROW + 1,
            0,
            SELECTOR_ROW + 1,
            7,
            "Este filtro recalcula las tablas y gráficas de Resumen y Análisis comercial.",
            &note_format(),
        )?;
        row = SELECTOR_ROW + 3;
    }

    // KPI band: four prominent tiles. When a responsible filter exists the
    // values are formulas with cached "Todos" results so the workbook looks
    // right even before Excel recalculates.
    let estimated = data.metrics.estimated_value.as_ref();
    let tiles: [KpiTile<'_>; 4] = if let Some(filter) = filter {
        let layout = &filter.layout;
        let leads = layout.sumif(layout.leads_col);
        let conversions = layout.sumif(layout.conversions_col);
        let rate_formula = format!("=IF({leads}=0,\"Sin datos\",{conversions}/{leads})");
        let rate_cached = data
            .metrics
            .conversion_rate
            .map(|rate| (rate / 100.0).to_string())
            .unwrap_or_else(|| "Sin datos".to_string());
        let estimated_tile = match estimated {
            None => KpiValue::Text("Sin columna"),
            Some(value) => {
                let valid = layout.sumif(layout.estimated_valid_col);
                let sum = layout.sumif(layout.estimated_sum_col);
                KpiValue::Formula {
                    formula: format!("=IF({valid}=0,\"Sin datos válidos\",{sum})"),
                    cached: value
                        .sum
                        .map(|sum| sum.to_string())
                        .unwrap_or_else(|| "Sin datos válidos".to_string()),
                }
            }
        };

        [
            (
                "Total de leads",
                KpiValue::Formula {
                    formula: format!("={leads}"),
                    cached: data.metrics.total_records.to_string(),
                },
                0xF1F5F9,
                "#,##0",
            ),
            (
                "Ventas realizadas",
                KpiValue::Formula {
                    formula: format!("={conversions}"),
                    cached: data.metrics.conversion_records.to_string(),
                },
                0xECFDF5,
                "#,##0",
            ),
            (
                "Tasa de venta",
                KpiValue::Formula {
                    formula: rate_formula,
                    cached: rate_cached,
                },
                0xEFF6FF,
                "0.0%",
            ),
            (
                "Valor de cotización total",
                estimated_tile,
                0xFFFBEB,
                "#,##0.00",
            ),
        ]
    } else {
        let estimated_tile = match estimated {
            None => KpiValue::Text("Sin columna"),
            Some(value) => match value.sum {
                Some(sum) => KpiValue::Number(sum),
                None => KpiValue::Text("Sin datos válidos"),
            },
        };
        let rate_tile = match data.metrics.conversion_rate {
            Some(rate) => KpiValue::Number(rate / 100.0),
            None => KpiValue::Text("Sin datos"),
        };

        [
            (
                "Total de leads",
                KpiValue::Number(data.metrics.total_records as f64),
                0xF1F5F9,
                "#,##0",
            ),
            (
                "Ventas realizadas",
                KpiValue::Number(data.metrics.conversion_records as f64),
                0xECFDF5,
                "#,##0",
            ),
            ("Tasa de venta", rate_tile, 0xEFF6FF, "0.0%"),
            (
                "Valor de cotización total",
                estimated_tile,
                0xFFFBEB,
                "#,##0.00",
            ),
        ]
    };

    for (index, (label, value, fill, number_format)) in tiles.into_iter().enumerate() {
        let first_col = (index as u16) * 2;
        write_kpi_tile(
            worksheet,
            row,
            first_col,
            first_col + 1,
            label,
            value,
            fill,
            number_format,
        )?;
    }
    worksheet.set_row_height(row, 18.0)?;
    worksheet.set_row_height(row + 1, 30.0)?;
    row += 2;

    let rate_note = if filter.is_some() {
        "La tasa de venta se calcula sobre los leads del filtro activo (o del total cuando se elige Todos). Una venta realizada es un registro marcado como venta en Configuración; no equivale a unidades vendidas ni confirma facturación.".to_string()
    } else {
        format!(
            "La tasa de venta se calcula sobre {} registro(s) incluido(s). Una venta realizada es un registro marcado como venta en Configuración; no equivale a unidades vendidas ni confirma facturación.",
            data.metrics.total_records
        )
    };
    worksheet.merge_range(row, 0, row, 7, &rate_note, &note_format())?;
    row += 2;

    write_estimated_value_section(worksheet, &mut row, data.metrics, filter)?;

    // One table and chart per dimension. Charts always point at the visible
    // table so removing the old helper sheet does not leave orphan series.
    let dimensions: [(&str, &DimensionBreakdown); 4] = [
        ("Estatus", &data.metrics.status),
        ("Prioridad", &data.metrics.priority),
        ("Origen", &data.metrics.source),
        ("Medio", &data.metrics.medium),
    ];

    for (title, breakdown) in dimensions {
        let section_row = row;
        worksheet.merge_range(
            row,
            0,
            row,
            2,
            &format!("Distribución por {}", title.to_lowercase()),
            &section_format(),
        )?;
        row += 1;

        if breakdown.column.is_none() {
            worksheet.merge_range(
                row,
                0,
                row,
                2,
                "No se detectó esta columna en el CSV; se omitió el desglose.",
                &note_format(),
            )?;
            row += 2;
            continue;
        }

        write_header_row(worksheet, row, &[title, "Registros", "Porcentaje"])?;
        row += 1;

        let first_data_row = row;
        let total = breakdown.total();
        let denominator = if total == 0 { 1.0 } else { total as f64 };

        for (index, bucket) in breakdown.buckets.iter().enumerate() {
            worksheet.write_string_with_format(
                row,
                0,
                &bucket.label,
                &category_format(&bucket.color_hex),
            )?;

            let filter_col = filter.and_then(|filter| {
                let columns = match title {
                    "Estatus" => &filter.layout.status_cols,
                    "Prioridad" => &filter.layout.priority_cols,
                    "Origen" => &filter.layout.source_cols,
                    _ => &filter.layout.medium_cols,
                };
                columns.get(index).copied()
            });

            if let (Some(filter), Some(column)) = (filter, filter_col) {
                let layout = &filter.layout;
                let leads = layout.sumif(layout.leads_col);
                let count = layout.sumif(column);
                write_formula_cell(
                    worksheet,
                    row,
                    1,
                    &format!("={count}"),
                    &bucket.count.to_string(),
                    &count_format(),
                )?;
                write_formula_cell(
                    worksheet,
                    row,
                    2,
                    &format!("=IF({leads}=0,0,{count}/{leads})"),
                    &(bucket.count as f64 / denominator).to_string(),
                    &percent_format(),
                )?;
            } else {
                worksheet.write_number_with_format(row, 1, bucket.count as f64, &count_format())?;
                worksheet.write_number_with_format(
                    row,
                    2,
                    bucket.count as f64 / denominator,
                    &percent_format(),
                )?;
            }
            row += 1;
        }
        let last_data_row = row.saturating_sub(1);

        worksheet.write_string_with_format(row, 0, "Total", &total_format())?;
        if let Some(filter) = filter {
            let layout = &filter.layout;
            let leads = layout.sumif(layout.leads_col);
            write_formula_cell(
                worksheet,
                row,
                1,
                &format!("={leads}"),
                &total.to_string(),
                &count_format(),
            )?;
            write_formula_cell(
                worksheet,
                row,
                2,
                &format!("=IF({leads}=0,0,1)"),
                if total == 0 { "0" } else { "1" },
                &percent_format(),
            )?;
        } else {
            worksheet.write_number_with_format(row, 1, total as f64, &count_format())?;
            let total_percent = if total == 0 { 0.0 } else { 1.0 };
            worksheet.write_number_with_format(row, 2, total_percent, &percent_format())?;
        }
        row += 1;

        if first_data_row <= last_data_row && total > 0 {
            let colors: Vec<Color> = breakdown
                .buckets
                .iter()
                .map(|bucket| parse_hex_color(&bucket.color_hex))
                .collect();
            match title {
                "Estatus" | "Prioridad" => {
                    let chart = pie_chart(
                        &format!("Leads por {}", title.to_lowercase()),
                        SUMMARY_SHEET,
                        first_data_row,
                        last_data_row,
                        0,
                        1,
                        &colors,
                    );
                    worksheet.insert_chart_with_offset(section_row, 4, &chart, 8, 8)?;
                }
                _ => {
                    let chart = bar_chart(
                        &format!("{} por registros", title),
                        "Registros",
                        SUMMARY_SHEET,
                        first_data_row,
                        last_data_row,
                        0,
                        1,
                        &colors,
                    );
                    worksheet.insert_chart_with_offset(section_row, 4, &chart, 8, 8)?;
                }
            }
        }

        row += 1;
    }

    // Warnings and notes.
    worksheet.write_string_with_format(row, 0, "Advertencias y notas", &section_format())?;
    row += 1;

    let mut warnings: Vec<String> = Vec::new();
    for warning in data
        .cleaning
        .warnings
        .iter()
        .chain(data.metrics.warnings.iter())
    {
        if !warnings.iter().any(|existing| existing == warning) {
            warnings.push(warning.clone());
        }
    }

    for (label, breakdown) in [
        ("estatus", &data.metrics.status),
        ("prioridad", &data.metrics.priority),
        ("origen", &data.metrics.source),
        ("medio", &data.metrics.medium),
    ] {
        if breakdown.uncatalogued_count > 0 {
            warnings.push(format!(
                "{} registro(s) tienen valores no catalogados en {label}.",
                breakdown.uncatalogued_count
            ));
        }
    }

    if warnings.is_empty() {
        worksheet.merge_range(
            row,
            0,
            row,
            7,
            "Sin advertencias: los desgloses reconcilian con el total incluido.",
            &note_format(),
        )?;
        row += 1;
    } else {
        for warning in &warnings {
            worksheet.merge_range(row, 0, row, 7, warning, &warning_format())?;
            row += 1;
        }
    }

    row += 1;
    worksheet.merge_range(
        row,
        0,
        row,
        7,
        "Los colores provienen de las categorías activas en Configuración. «Sin dato» y «Sin catalogar» usan colores neutros.",
        &note_format(),
    )?;

    worksheet.set_zoom(90);
    Ok(())
}

fn write_estimated_value_section(
    worksheet: &mut Worksheet,
    row: &mut u32,
    metrics: &ReportMetrics,
    filter: Option<&FilterContext>,
) -> Result<(), ReportError> {
    worksheet.merge_range(*row, 0, *row, 4, "Valor de cotización", &section_format())?;
    *row += 1;

    let Some(estimated) = &metrics.estimated_value else {
        worksheet.merge_range(
            *row,
            0,
            *row,
            4,
            "No se detectó una columna de valor de cotización; se omitió este análisis.",
            &note_format(),
        )?;
        *row += 2;
        return Ok(());
    };

    write_header_row(worksheet, *row, &["Métrica", "Resultado", "Leads"])?;
    *row += 1;

    let metric_rows: [(&str, Option<f64>, usize); 4] = [
        (
            "Suma de valores de los leads",
            estimated.sum,
            estimated.valid_count,
        ),
        (
            "Promedio de valor por lead",
            estimated.average,
            estimated.valid_count,
        ),
        ("Leads sin valor de cotización", None, estimated.empty_count),
        (
            "Valores no reconocidos (excluidos)",
            None,
            estimated.invalid_count,
        ),
    ];
    for (index, (label, value, count)) in metric_rows.iter().enumerate() {
        worksheet.write_string(*row, 0, *label)?;
        if let Some(filter) = filter {
            let layout = &filter.layout;
            let valid = layout.sumif(layout.estimated_valid_col);
            let sum = layout.sumif(layout.estimated_sum_col);
            let (formula, cached) = match index {
                0 => (
                    format!("=IF({valid}=0,\"Sin datos\",{sum})"),
                    (*value)
                        .map(|value| value.to_string())
                        .unwrap_or_else(|| "Sin datos".to_string()),
                ),
                1 => (
                    format!("=IF({valid}=0,\"Sin datos\",{sum}/{valid})"),
                    (*value)
                        .map(|value| value.to_string())
                        .unwrap_or_else(|| "Sin datos".to_string()),
                ),
                2 => (
                    format!("={}", layout.sumif(layout.estimated_empty_col)),
                    count.to_string(),
                ),
                _ => (
                    format!("={}", layout.sumif(layout.estimated_invalid_col)),
                    count.to_string(),
                ),
            };
            write_formula_cell(worksheet, *row, 1, &formula, &cached, &decimal_format())?;
            let count_formula = if index < 2 {
                layout.sumif(layout.estimated_valid_col)
            } else if index == 2 {
                layout.sumif(layout.estimated_empty_col)
            } else {
                layout.sumif(layout.estimated_invalid_col)
            };
            write_formula_cell(
                worksheet,
                *row,
                2,
                &format!("={count_formula}"),
                &count.to_string(),
                &count_format(),
            )?;
        } else {
            match value {
                Some(value) => {
                    worksheet.write_number_with_format(*row, 1, *value, &decimal_format())?;
                }
                None => {
                    worksheet.write_string_with_format(*row, 1, "—", &note_format())?;
                }
            }
            worksheet.write_number_with_format(*row, 2, *count as f64, &count_format())?;
        }
        *row += 1;
    }

    *row += 1;
    write_estimated_value_help(worksheet, row, &estimated.invalid_samples, 4)?;
    worksheet.merge_range(
        *row,
        0,
        *row,
        4,
        "El valor de cotización proviene de la columna de valor de cotización del CSV y no representa facturación real.",
        &note_format(),
    )?;
    *row += 2;

    write_estimated_value_by_status_section(worksheet, row, metrics, filter)?;
    write_estimated_value_by_product_section(worksheet, row, metrics, filter)?;

    *row += 1;
    Ok(())
}

fn write_estimated_value_by_status_section(
    worksheet: &mut Worksheet,
    row: &mut u32,
    metrics: &ReportMetrics,
    filter: Option<&FilterContext>,
) -> Result<(), ReportError> {
    let Some(by_status) = metrics.estimated_value_by_status.as_deref() else {
        worksheet.merge_range(
            *row,
            0,
            *row,
            4,
            "No se detectó la columna de estatus; se omitió el desglose del valor de cotización por estatus.",
            &note_format(),
        )?;
        *row += 2;
        return Ok(());
    };

    if by_status.is_empty() {
        worksheet.merge_range(
            *row,
            0,
            *row,
            4,
            "No hay registros con estatus para desglosar el valor de cotización.",
            &note_format(),
        )?;
        *row += 2;
        return Ok(());
    }

    let section_row = *row;
    worksheet.merge_range(
        *row,
        0,
        *row,
        4,
        "Valor de cotización por estatus",
        &section_format(),
    )?;
    *row += 1;
    write_wrapped_header_row(
        worksheet,
        *row,
        &[
            "Estatus",
            "Suma",
            "Con valor de cotización",
            "Sin valor de cotización",
            "Valor no reconocido",
        ],
    )?;
    *row += 1;
    let first_data_row = *row;

    for (index, group) in by_status.iter().enumerate() {
        worksheet.write_string_with_format(
            *row,
            0,
            &group.label,
            &category_format(&group.color_hex),
        )?;
        if let Some(filter) = filter {
            let layout = &filter.layout;
            if let (Some(sum_col), Some(valid_col), Some(empty_col), Some(invalid_col)) = (
                layout.estimated_status_sum_cols.get(index),
                layout.estimated_status_valid_cols.get(index),
                layout.estimated_status_empty_cols.get(index),
                layout.estimated_status_invalid_cols.get(index),
            ) {
                let valid = layout.sumif(*valid_col);
                write_formula_cell(
                    worksheet,
                    *row,
                    1,
                    &format!("=IF({valid}=0,0,{})", layout.sumif(*sum_col)),
                    &group.sum.unwrap_or(0.0).to_string(),
                    &decimal_format(),
                )?;
                write_formula_cell(
                    worksheet,
                    *row,
                    2,
                    &format!("={}", layout.sumif(*valid_col)),
                    &group.valid_count.to_string(),
                    &count_format(),
                )?;
                write_formula_cell(
                    worksheet,
                    *row,
                    3,
                    &format!("={}", layout.sumif(*empty_col)),
                    &group.empty_count.to_string(),
                    &count_format(),
                )?;
                write_formula_cell(
                    worksheet,
                    *row,
                    4,
                    &format!("={}", layout.sumif(*invalid_col)),
                    &group.invalid_count.to_string(),
                    &count_format(),
                )?;
            }
        } else {
            worksheet.write_number_with_format(
                *row,
                1,
                group.sum.unwrap_or(0.0),
                &decimal_format(),
            )?;
            worksheet.write_number_with_format(
                *row,
                2,
                group.valid_count as f64,
                &count_format(),
            )?;
            worksheet.write_number_with_format(
                *row,
                3,
                group.empty_count as f64,
                &count_format(),
            )?;
            worksheet.write_number_with_format(
                *row,
                4,
                group.invalid_count as f64,
                &count_format(),
            )?;
        }
        *row += 1;
    }
    let last_data_row = *row - 1;

    let total_sum: f64 = by_status.iter().filter_map(|group| group.sum).sum();
    let total_valid: usize = by_status.iter().map(|group| group.valid_count).sum();
    let total_empty: usize = by_status.iter().map(|group| group.empty_count).sum();
    let total_invalid: usize = by_status.iter().map(|group| group.invalid_count).sum();
    worksheet.write_string_with_format(*row, 0, "Total", &total_format())?;
    if filter.is_some() {
        for (column, cached) in [
            (1u16, total_sum.to_string()),
            (2, total_valid.to_string()),
            (3, total_empty.to_string()),
            (4, total_invalid.to_string()),
        ] {
            let range = format!(
                "{}{}:{}{}",
                column_name(column),
                first_data_row + 1,
                column_name(column),
                last_data_row + 1
            );
            let format = if column == 1 {
                decimal_format()
            } else {
                count_format()
            };
            write_formula_cell(
                worksheet,
                *row,
                column,
                &format!("=SUM({range})"),
                &cached,
                &format,
            )?;
        }
    } else {
        worksheet.write_number_with_format(*row, 1, total_sum, &decimal_format())?;
        worksheet.write_number_with_format(*row, 2, total_valid as f64, &count_format())?;
        worksheet.write_number_with_format(*row, 3, total_empty as f64, &count_format())?;
        worksheet.write_number_with_format(*row, 4, total_invalid as f64, &count_format())?;
    }
    *row += 1;

    worksheet.merge_range(
        *row,
        0,
        *row,
        4,
        "Si no hubo valores reconocidos se muestra 0.00; un lead sin valor de cotización no se cuenta como cero del CRM.",
        &note_format(),
    )?;
    *row += 1;

    if by_status.iter().any(|group| group.sum.is_some()) {
        let colors: Vec<Color> = by_status
            .iter()
            .map(|group| parse_hex_color(&group.color_hex))
            .collect();
        let chart = bar_chart(
            "Valor de cotización por estatus",
            "Valor de cotización",
            SUMMARY_SHEET,
            first_data_row,
            last_data_row,
            0,
            1,
            &colors,
        );
        worksheet.insert_chart_with_offset(section_row, 6, &chart, 8, 8)?;
    } else {
        worksheet.merge_range(
            *row,
            0,
            *row,
            4,
            "No hay valores de cotización por estatus; no se dibujó la gráfica.",
            &note_format(),
        )?;
        *row += 1;
    }

    *row += 1;
    Ok(())
}

fn write_estimated_value_by_product_section(
    worksheet: &mut Worksheet,
    row: &mut u32,
    metrics: &ReportMetrics,
    filter: Option<&FilterContext>,
) -> Result<(), ReportError> {
    let Some(by_product) = metrics.estimated_value_by_product.as_deref() else {
        worksheet.merge_range(
            *row,
            0,
            *row,
            4,
            "No se detectó una columna de producto; se omitió el valor de cotización por producto.",
            &note_format(),
        )?;
        *row += 2;
        return Ok(());
    };

    if by_product.is_empty() {
        worksheet.merge_range(
            *row,
            0,
            *row,
            4,
            "No hay registros con producto para desglosar el valor de cotización.",
            &note_format(),
        )?;
        *row += 2;
        return Ok(());
    }

    let section_row = *row;
    worksheet.merge_range(
        *row,
        0,
        *row,
        4,
        "Valor de cotización por producto",
        &section_format(),
    )?;
    *row += 1;
    write_wrapped_header_row(
        worksheet,
        *row,
        &[
            "Producto",
            "Suma",
            "Con valor de cotización",
            "Sin valor de cotización",
            "Valor no reconocido",
        ],
    )?;
    *row += 1;
    let first_data_row = *row;

    for (index, group) in by_product.iter().enumerate() {
        worksheet.write_string_with_format(
            *row,
            0,
            &group.label,
            &category_format(&group.color_hex),
        )?;
        if let Some(filter) = filter {
            let layout = &filter.layout;
            if let (Some(sum_col), Some(valid_col), Some(empty_col), Some(invalid_col)) = (
                layout.estimated_product_sum_cols.get(index),
                layout.estimated_product_valid_cols.get(index),
                layout.estimated_product_empty_cols.get(index),
                layout.estimated_product_invalid_cols.get(index),
            ) {
                let valid = layout.sumif(*valid_col);
                write_formula_cell(
                    worksheet,
                    *row,
                    1,
                    &format!("=IF({valid}=0,0,{})", layout.sumif(*sum_col)),
                    &group.sum.unwrap_or(0.0).to_string(),
                    &decimal_format(),
                )?;
                write_formula_cell(
                    worksheet,
                    *row,
                    2,
                    &format!("={}", layout.sumif(*valid_col)),
                    &group.valid_count.to_string(),
                    &count_format(),
                )?;
                write_formula_cell(
                    worksheet,
                    *row,
                    3,
                    &format!("={}", layout.sumif(*empty_col)),
                    &group.empty_count.to_string(),
                    &count_format(),
                )?;
                write_formula_cell(
                    worksheet,
                    *row,
                    4,
                    &format!("={}", layout.sumif(*invalid_col)),
                    &group.invalid_count.to_string(),
                    &count_format(),
                )?;
            }
        } else {
            worksheet.write_number_with_format(
                *row,
                1,
                group.sum.unwrap_or(0.0),
                &decimal_format(),
            )?;
            worksheet.write_number_with_format(
                *row,
                2,
                group.valid_count as f64,
                &count_format(),
            )?;
            worksheet.write_number_with_format(
                *row,
                3,
                group.empty_count as f64,
                &count_format(),
            )?;
            worksheet.write_number_with_format(
                *row,
                4,
                group.invalid_count as f64,
                &count_format(),
            )?;
        }
        *row += 1;
    }
    let last_data_row = *row - 1;

    let total_sum: f64 = by_product.iter().filter_map(|group| group.sum).sum();
    let total_valid: usize = by_product.iter().map(|group| group.valid_count).sum();
    let total_empty: usize = by_product.iter().map(|group| group.empty_count).sum();
    let total_invalid: usize = by_product.iter().map(|group| group.invalid_count).sum();
    worksheet.write_string_with_format(*row, 0, "Total", &total_format())?;
    if filter.is_some() {
        for (column, cached) in [
            (1u16, total_sum.to_string()),
            (2, total_valid.to_string()),
            (3, total_empty.to_string()),
            (4, total_invalid.to_string()),
        ] {
            let range = format!(
                "{}{}:{}{}",
                column_name(column),
                first_data_row + 1,
                column_name(column),
                last_data_row + 1
            );
            let format = if column == 1 {
                decimal_format()
            } else {
                count_format()
            };
            write_formula_cell(
                worksheet,
                *row,
                column,
                &format!("=SUM({range})"),
                &cached,
                &format,
            )?;
        }
    } else {
        worksheet.write_number_with_format(*row, 1, total_sum, &decimal_format())?;
        worksheet.write_number_with_format(*row, 2, total_valid as f64, &count_format())?;
        worksheet.write_number_with_format(*row, 3, total_empty as f64, &count_format())?;
        worksheet.write_number_with_format(*row, 4, total_invalid as f64, &count_format())?;
    }
    *row += 1;

    worksheet.merge_range(
        *row,
        0,
        *row,
        4,
        "Los leads sin producto se agrupan en «Sin producto». La suma de los productos coincide con el total del reporte.",
        &note_format(),
    )?;
    *row += 1;

    if by_product.iter().any(|group| group.sum.is_some()) {
        let colors: Vec<Color> = by_product
            .iter()
            .map(|group| parse_hex_color(&group.color_hex))
            .collect();
        let chart = bar_chart(
            "Valor de cotización por producto",
            "Valor de cotización",
            SUMMARY_SHEET,
            first_data_row,
            last_data_row,
            0,
            1,
            &colors,
        );
        worksheet.insert_chart_with_offset(section_row, 6, &chart, 8, 8)?;
    } else {
        worksheet.merge_range(
            *row,
            0,
            *row,
            4,
            "No hay valores de cotización por producto; no se dibujó la gráfica.",
            &note_format(),
        )?;
        *row += 1;
    }

    *row += 1;
    Ok(())
}

/// Explains valid, empty and invalid values next to every estimated-value
/// table. The same wording appears in the reading guide so users can audit a
/// figure without leaving the sheet.
fn write_estimated_value_help(
    worksheet: &mut Worksheet,
    row: &mut u32,
    invalid_samples: &[String],
    last_col: u16,
) -> Result<(), ReportError> {
    worksheet.merge_range(
        *row,
        0,
        *row,
        last_col,
        "Cómo interpretar los valores",
        &section_format(),
    )?;
    *row += 1;

    for note in [VALID_VALUE_NOTE, EMPTY_VALUE_NOTE, INVALID_VALUE_NOTE] {
        worksheet.merge_range(*row, 0, *row, last_col, note, &note_format())?;
        *row += 1;
    }

    if !invalid_samples.is_empty() {
        worksheet.merge_range(
            *row,
            0,
            *row,
            last_col,
            &format!(
                "Ejemplos de valores no reconocidos detectados en el archivo: {}.",
                quoted_samples(invalid_samples)
            ),
            &warning_format(),
        )?;
        *row += 1;
    }

    Ok(())
}
fn write_commercial_analysis(
    workbook: &mut Workbook,
    data: &ReportData<'_>,
    filter: Option<&FilterContext>,
) -> Result<(), ReportError> {
    let worksheet = workbook.add_worksheet();
    worksheet.set_name(COMMERCIAL_SHEET)?;
    worksheet.set_tab_color(Color::RGB(0x0E7490));
    worksheet.set_column_width(0, 30.0)?;
    worksheet.set_column_width(1, 14.0)?;
    worksheet.set_column_width(2, 20.0)?;
    worksheet.set_column_range_width(3, 5, 14.0)?;
    worksheet.set_column_range_width(6, 12, 12.0)?;

    let mut row = 0u32;
    worksheet.merge_range(row, 0, row, 5, "Análisis comercial", &title_format())?;
    row += 1;
    worksheet.merge_range(
        row,
        0,
        row,
        5,
        "Los cruces cuentan registros, no unidades vendidas. Las ventas realizadas solo incluyen estatus marcados como venta en Configuración.",
        &note_format(),
    )?;
    row += 1;
    worksheet.merge_range(
        row,
        0,
        row,
        5,
        "Consulta la hoja «Guía de lectura» para el significado de cada indicador y valor.",
        &note_format(),
    )?;
    row += 1;

    if filter.is_some() {
        write_formula_cell(
            worksheet,
            row,
            0,
            "=\"Filtro activo: \"&ResponsableSeleccionado",
            "Filtro activo: Todos",
            &section_format(),
        )?;
        row += 1;
        worksheet.merge_range(
            row,
            0,
            row,
            5,
            "El filtro se cambia desde la hoja Resumen y afecta a todas las secciones de esta hoja.",
            &note_format(),
        )?;
        row += 2;
    } else {
        row += 1;
    }

    write_responsible_leads(worksheet, &mut row, data.metrics, filter)?;
    write_group_section(
        worksheet,
        &mut row,
        "Ventas por producto",
        data.metrics.conversions_by_product.as_deref(),
        true,
        filter,
        filter.map(|filter| filter.layout.product_cols.as_slice()),
        filter.map(|filter| filter.layout.product_conversion_cols.as_slice()),
    )?;
    write_group_section(
        worksheet,
        &mut row,
        "Ventas por origen",
        data.metrics.conversions_by_source.as_deref(),
        false,
        filter,
        filter.map(|filter| filter.layout.source_cols.as_slice()),
        filter.map(|filter| filter.layout.source_conversion_cols.as_slice()),
    )?;
    write_group_section(
        worksheet,
        &mut row,
        "Ventas por medio",
        data.metrics.conversions_by_medium.as_deref(),
        false,
        filter,
        filter.map(|filter| filter.layout.medium_cols.as_slice()),
        filter.map(|filter| filter.layout.medium_conversion_cols.as_slice()),
    )?;
    write_group_section(
        worksheet,
        &mut row,
        "Ventas por prioridad",
        data.metrics.conversions_by_priority.as_deref(),
        false,
        filter,
        filter.map(|filter| filter.layout.priority_cols.as_slice()),
        filter.map(|filter| filter.layout.priority_conversion_cols.as_slice()),
    )?;

    write_matrix(
        worksheet,
        &mut row,
        "Estatus por responsable",
        &data.metrics.status,
        data.metrics.status_by_responsible.as_deref(),
        filter,
        filter.map(|filter| filter.layout.status_cols.as_slice()),
    )?;
    write_matrix(
        worksheet,
        &mut row,
        "Prioridad por responsable",
        &data.metrics.priority,
        data.metrics.priority_by_responsible.as_deref(),
        filter,
        filter.map(|filter| filter.layout.priority_cols.as_slice()),
    )?;

    write_estimated_value(worksheet, &mut row, data.metrics, filter)?;

    worksheet.set_zoom(85);
    Ok(())
}

fn write_responsible_leads(
    worksheet: &mut Worksheet,
    row: &mut u32,
    metrics: &ReportMetrics,
    filter: Option<&FilterContext>,
) -> Result<(), ReportError> {
    let section_row = *row;
    worksheet.merge_range(*row, 0, *row, 4, "Leads por responsable", &section_format())?;
    *row += 1;

    if let Some(filter) = filter {
        let layout = &filter.layout;
        let Some(details) = metrics.responsible_details.as_deref() else {
            worksheet.merge_range(
                *row,
                0,
                *row,
                4,
                "No se detectó la columna de responsable; se omitió este cruce.",
                &note_format(),
            )?;
            *row += 2;
            return Ok(());
        };

        if details.is_empty() {
            worksheet.merge_range(
                *row,
                0,
                *row,
                4,
                "No hay registros para este cruce con los filtros actuales.",
                &note_format(),
            )?;
            *row += 2;
            return Ok(());
        }

        let total_leads = metrics.total_records;
        let total_conversions = metrics.conversion_records;
        let leads_total = layout.sumif(layout.leads_col);
        let conversions_total = layout.sumif(layout.conversions_col);

        write_header_row(
            worksheet,
            *row,
            &["Responsable", "Leads", "Ventas realizadas", "% del total"],
        )?;
        *row += 1;
        let first_data_row = *row;

        for detail in details {
            let excel_row = *row + 1;
            worksheet.write_string(*row, 0, &detail.label)?;
            write_formula_cell(
                worksheet,
                *row,
                1,
                &format!(
                    "=IF(OR(ResponsableSeleccionado=\"{ALL_RESPONSIBLES}\",ResponsableSeleccionado=$A{excel_row}),{},\"\")",
                    layout.sumif_by_row(layout.leads_col, *row)
                ),
                &detail.total.to_string(),
                &count_format(),
            )?;
            write_formula_cell(
                worksheet,
                *row,
                2,
                &format!(
                    "=IF(OR(ResponsableSeleccionado=\"{ALL_RESPONSIBLES}\",ResponsableSeleccionado=$A{excel_row}),{},\"\")",
                    layout.sumif_by_row(layout.conversions_col, *row)
                ),
                &detail.conversions.to_string(),
                &count_format(),
            )?;
            write_formula_cell(
                worksheet,
                *row,
                3,
                &format!(
                    "=IF(OR(B{excel_row}=\"\",{leads_total}=0),\"\",B{excel_row}/{leads_total})"
                ),
                &share_of_total(detail.total, total_leads).to_string(),
                &percent_format(),
            )?;
            *row += 1;
        }
        let last_data_row = *row - 1;

        worksheet.write_string_with_format(*row, 0, "Total", &total_format())?;
        write_formula_cell(
            worksheet,
            *row,
            1,
            &format!("={leads_total}"),
            &total_leads.to_string(),
            &count_format(),
        )?;
        write_formula_cell(
            worksheet,
            *row,
            2,
            &format!("={conversions_total}"),
            &total_conversions.to_string(),
            &count_format(),
        )?;
        write_formula_cell(
            worksheet,
            *row,
            3,
            &format!("=IF(B{}=0,0,1)", *row + 1),
            if total_leads == 0 { "0" } else { "1" },
            &percent_format(),
        )?;
        *row += 1;

        worksheet.merge_range(
            *row,
            0,
            *row,
            4,
            "El porcentaje representa la participación de cada responsable sobre el total de leads de esta sección.",
            &note_format(),
        )?;
        *row += 1;

        let muted = Format::new()
            .set_font_size(10.0)
            .set_font_color(Color::RGB(0x94A3B8));
        let rule = format!(
            "=AND(ResponsableSeleccionado<>\"{ALL_RESPONSIBLES}\",$A{}<>ResponsableSeleccionado)",
            first_data_row + 1
        );
        let conditional = ConditionalFormatFormula::new()
            .set_rule(rule.as_str())
            .set_format(&muted);
        worksheet.add_conditional_format(first_data_row, 0, last_data_row, 3, &conditional)?;

        if total_leads > 0 {
            let colors: Vec<Color> = details
                .iter()
                .enumerate()
                .map(|(index, _)| Color::RGB(AGENT_PALETTE[index % AGENT_PALETTE.len()]))
                .collect();
            let chart = pie_chart(
                "Leads por responsable",
                COMMERCIAL_SHEET,
                first_data_row,
                last_data_row,
                0,
                1,
                &colors,
            );
            worksheet.insert_chart_with_offset(section_row, 5, &chart, 8, 8)?;
        }

        *row += 1;
        return Ok(());
    }

    let Some(groups) = metrics.records_by_responsible.as_deref() else {
        worksheet.merge_range(
            *row,
            0,
            *row,
            4,
            "No se detectó la columna de responsable; se omitió este cruce.",
            &note_format(),
        )?;
        *row += 2;
        return Ok(());
    };

    if groups.is_empty() {
        worksheet.merge_range(
            *row,
            0,
            *row,
            4,
            "No hay registros para este cruce con los filtros actuales.",
            &note_format(),
        )?;
        *row += 2;
        return Ok(());
    }

    let total_leads: usize = groups.iter().map(|group| group.total).sum();
    let total_conversions: usize = groups.iter().map(|group| group.conversions).sum();

    write_header_row(
        worksheet,
        *row,
        &["Responsable", "Leads", "Ventas realizadas", "% del total"],
    )?;
    *row += 1;
    let first_data_row = *row;

    for group in groups {
        worksheet.write_string(*row, 0, &group.label)?;
        worksheet.write_number_with_format(*row, 1, group.total as f64, &count_format())?;
        worksheet.write_number_with_format(*row, 2, group.conversions as f64, &count_format())?;
        worksheet.write_number_with_format(
            *row,
            3,
            share_of_total(group.total, total_leads),
            &percent_format(),
        )?;
        *row += 1;
    }
    let last_data_row = *row - 1;

    worksheet.write_string_with_format(*row, 0, "Total", &total_format())?;
    worksheet.write_number_with_format(*row, 1, total_leads as f64, &count_format())?;
    worksheet.write_number_with_format(*row, 2, total_conversions as f64, &count_format())?;
    worksheet.write_number_with_format(
        *row,
        3,
        share_of_total(total_leads, total_leads),
        &percent_format(),
    )?;
    *row += 1;

    worksheet.merge_range(
        *row,
        0,
        *row,
        4,
        "El porcentaje representa la participación de cada responsable sobre el total de leads de esta sección.",
        &note_format(),
    )?;
    *row += 1;

    if total_leads > 0 {
        let colors: Vec<Color> = groups
            .iter()
            .enumerate()
            .map(|(index, _)| Color::RGB(AGENT_PALETTE[index % AGENT_PALETTE.len()]))
            .collect();
        let chart = pie_chart(
            "Leads por responsable",
            COMMERCIAL_SHEET,
            first_data_row,
            last_data_row,
            0,
            1,
            &colors,
        );
        worksheet.insert_chart_with_offset(section_row, 5, &chart, 8, 8)?;
    }

    *row += 1;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn write_group_section(
    worksheet: &mut Worksheet,
    row: &mut u32,
    title: &str,
    groups: Option<&[GroupCount]>,
    with_chart: bool,
    filter: Option<&FilterContext>,
    count_cols: Option<&[u16]>,
    conversion_cols: Option<&[u16]>,
) -> Result<(), ReportError> {
    let section_row = *row;
    worksheet.merge_range(*row, 0, *row, 4, title, &section_format())?;
    *row += 1;

    let Some(groups) = groups else {
        worksheet.merge_range(
            *row,
            0,
            *row,
            4,
            "No se detectó la columna necesaria; se omitió este cruce.",
            &note_format(),
        )?;
        *row += 2;
        return Ok(());
    };

    if groups.is_empty() {
        worksheet.merge_range(
            *row,
            0,
            *row,
            4,
            "No hay registros para este cruce con los filtros actuales.",
            &note_format(),
        )?;
        *row += 2;
        return Ok(());
    }

    let total_records: usize = groups.iter().map(|group| group.total).sum();
    let total_conversions: usize = groups.iter().map(|group| group.conversions).sum();

    write_header_row(
        worksheet,
        *row,
        &["Grupo", "Registros", "Ventas realizadas", "% del total"],
    )?;
    *row += 1;
    let first_data_row = *row;

    for (index, group) in groups.iter().enumerate() {
        worksheet.write_string(*row, 0, &group.label)?;
        let count_col = count_cols.and_then(|columns| columns.get(index).copied());
        let conversion_col = conversion_cols.and_then(|columns| columns.get(index).copied());

        if let (Some(filter), Some(count_col), Some(conversion_col)) =
            (filter, count_col, conversion_col)
        {
            let layout = &filter.layout;
            let conversions_total = layout.sumif(layout.conversions_col);
            write_formula_cell(
                worksheet,
                *row,
                1,
                &format!("={}", layout.sumif(count_col)),
                &group.total.to_string(),
                &count_format(),
            )?;
            write_formula_cell(
                worksheet,
                *row,
                2,
                &format!("={}", layout.sumif(conversion_col)),
                &group.conversions.to_string(),
                &count_format(),
            )?;
            write_formula_cell(
                worksheet,
                *row,
                3,
                &format!(
                    "=IF({conversions_total}=0,0,C{}/{conversions_total})",
                    *row + 1
                ),
                &share_of_total(group.conversions, total_conversions).to_string(),
                &percent_format(),
            )?;
        } else {
            worksheet.write_number_with_format(*row, 1, group.total as f64, &count_format())?;
            worksheet.write_number_with_format(
                *row,
                2,
                group.conversions as f64,
                &count_format(),
            )?;
            worksheet.write_number_with_format(
                *row,
                3,
                share_of_total(group.conversions, total_conversions),
                &percent_format(),
            )?;
        }
        *row += 1;
    }
    let last_data_row = *row - 1;

    worksheet.write_string_with_format(*row, 0, "Total", &total_format())?;
    if let Some(filter) = filter {
        let layout = &filter.layout;
        write_formula_cell(
            worksheet,
            *row,
            1,
            &format!("={}", layout.sumif(layout.leads_col)),
            &total_records.to_string(),
            &count_format(),
        )?;
        write_formula_cell(
            worksheet,
            *row,
            2,
            &format!("={}", layout.sumif(layout.conversions_col)),
            &total_conversions.to_string(),
            &count_format(),
        )?;
        write_formula_cell(
            worksheet,
            *row,
            3,
            &format!("=IF(C{}=0,0,1)", *row + 1),
            if total_conversions == 0 { "0" } else { "1" },
            &percent_format(),
        )?;
    } else {
        worksheet.write_number_with_format(*row, 1, total_records as f64, &count_format())?;
        worksheet.write_number_with_format(*row, 2, total_conversions as f64, &count_format())?;
        worksheet.write_number_with_format(
            *row,
            3,
            share_of_total(total_conversions, total_conversions),
            &percent_format(),
        )?;
    }
    *row += 1;

    worksheet.merge_range(
        *row,
        0,
        *row,
        4,
        "El porcentaje representa la participación de cada grupo sobre el total de ventas realizadas de esta sección.",
        &note_format(),
    )?;
    *row += 1;

    if with_chart {
        let chart = bar_chart(
            title,
            "Ventas realizadas",
            COMMERCIAL_SHEET,
            first_data_row,
            last_data_row,
            0,
            2,
            &[],
        );
        worksheet.insert_chart_with_offset(section_row, 5, &chart, 8, 8)?;
    }

    *row += 1;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn write_matrix(
    worksheet: &mut Worksheet,
    row: &mut u32,
    title: &str,
    breakdown: &DimensionBreakdown,
    groups: Option<&[GroupBreakdown]>,
    filter: Option<&FilterContext>,
    filter_cols: Option<&[u16]>,
) -> Result<(), ReportError> {
    worksheet.merge_range(*row, 0, *row, 5, title, &section_format())?;
    *row += 1;

    if breakdown.column.is_none() || groups.is_none() {
        worksheet.merge_range(
            *row,
            0,
            *row,
            5,
            "No se detectaron las columnas necesarias; se omitió esta matriz.",
            &note_format(),
        )?;
        *row += 2;
        return Ok(());
    }

    let groups = groups.unwrap_or_default();
    if groups.is_empty() {
        worksheet.merge_range(
            *row,
            0,
            *row,
            5,
            "No hay registros para esta matriz con los filtros actuales.",
            &note_format(),
        )?;
        *row += 2;
        return Ok(());
    }

    worksheet.write_string_with_format(*row, 0, "Responsable", &header_format())?;
    for (index, bucket) in breakdown.buckets.iter().enumerate() {
        worksheet.write_string_with_format(
            *row,
            (index + 1) as u16,
            &bucket.label,
            &category_format(&bucket.color_hex),
        )?;
    }
    let total_column = (breakdown.buckets.len() + 1) as u16;
    worksheet.write_string_with_format(*row, total_column, "Total", &header_format())?;
    *row += 1;
    let first_data_row = *row;

    for group in groups {
        let excel_row = *row + 1;
        worksheet.write_string(*row, 0, &group.label)?;
        for (index, bucket) in breakdown.buckets.iter().enumerate() {
            let count = group
                .buckets
                .iter()
                .find(|candidate| candidate.key == bucket.key)
                .map(|candidate| candidate.count)
                .unwrap_or(0);

            if let (Some(filter), Some(column)) = (
                filter,
                filter_cols.and_then(|columns| columns.get(index).copied()),
            ) {
                let layout = &filter.layout;
                write_formula_cell(
                    worksheet,
                    *row,
                    (index + 1) as u16,
                    &format!(
                        "=IF(OR(ResponsableSeleccionado=\"{ALL_RESPONSIBLES}\",ResponsableSeleccionado=$A{excel_row}),{},\"\")",
                        layout.sumif_by_row(column, *row)
                    ),
                    &count.to_string(),
                    &count_format(),
                )?;
            } else {
                worksheet.write_number_with_format(
                    *row,
                    (index + 1) as u16,
                    count as f64,
                    &count_format(),
                )?;
            }
        }

        if let Some(filter) = filter {
            let leads = filter.layout.sumif_by_row(filter.layout.leads_col, *row);
            write_formula_cell(
                worksheet,
                *row,
                total_column,
                &format!(
                    "=IF(OR(ResponsableSeleccionado=\"{ALL_RESPONSIBLES}\",ResponsableSeleccionado=$A{excel_row}),{leads},\"\")"
                ),
                &group.total.to_string(),
                &count_format(),
            )?;
        } else {
            worksheet.write_number_with_format(
                *row,
                total_column,
                group.total as f64,
                &count_format(),
            )?;
        }
        *row += 1;
    }
    let last_data_row = *row - 1;

    worksheet.write_string_with_format(*row, 0, "Total", &total_format())?;
    if let Some(filter) = filter {
        let layout = &filter.layout;
        for (index, bucket) in breakdown.buckets.iter().enumerate() {
            if let Some(column) = filter_cols.and_then(|columns| columns.get(index).copied()) {
                write_formula_cell(
                    worksheet,
                    *row,
                    (index + 1) as u16,
                    &format!("={}", layout.sumif(column)),
                    &bucket.count.to_string(),
                    &count_format(),
                )?;
            } else {
                let count: usize = groups
                    .iter()
                    .map(|group| {
                        group
                            .buckets
                            .iter()
                            .find(|candidate| candidate.key == bucket.key)
                            .map(|candidate| candidate.count)
                            .unwrap_or(0)
                    })
                    .sum();
                worksheet.write_number_with_format(
                    *row,
                    (index + 1) as u16,
                    count as f64,
                    &count_format(),
                )?;
            }
        }
        let grand_total: usize = groups.iter().map(|group| group.total).sum();
        write_formula_cell(
            worksheet,
            *row,
            total_column,
            &format!("={}", layout.sumif(layout.leads_col)),
            &grand_total.to_string(),
            &count_format(),
        )?;
    } else {
        for (index, bucket) in breakdown.buckets.iter().enumerate() {
            let count: usize = groups
                .iter()
                .map(|group| {
                    group
                        .buckets
                        .iter()
                        .find(|candidate| candidate.key == bucket.key)
                        .map(|candidate| candidate.count)
                        .unwrap_or(0)
                })
                .sum();
            worksheet.write_number_with_format(
                *row,
                (index + 1) as u16,
                count as f64,
                &count_format(),
            )?;
        }
        let grand_total: usize = groups.iter().map(|group| group.total).sum();
        worksheet.write_number_with_format(
            *row,
            total_column,
            grand_total as f64,
            &count_format(),
        )?;
    }
    *row += 1;

    if filter.is_some() {
        let muted = Format::new()
            .set_font_size(10.0)
            .set_font_color(Color::RGB(0x94A3B8));
        let rule = format!(
            "=AND(ResponsableSeleccionado<>\"{ALL_RESPONSIBLES}\",$A{}<>ResponsableSeleccionado)",
            first_data_row + 1
        );
        let conditional = ConditionalFormatFormula::new()
            .set_rule(rule.as_str())
            .set_format(&muted);
        worksheet.add_conditional_format(
            first_data_row,
            0,
            last_data_row,
            total_column,
            &conditional,
        )?;
    }

    *row += 1;
    Ok(())
}

fn write_estimated_value(
    worksheet: &mut Worksheet,
    row: &mut u32,
    metrics: &ReportMetrics,
    filter: Option<&FilterContext>,
) -> Result<(), ReportError> {
    worksheet.merge_range(*row, 0, *row, 3, "Valor de cotización", &section_format())?;
    *row += 1;

    let Some(estimated) = &metrics.estimated_value else {
        worksheet.merge_range(
            *row,
            0,
            *row,
            3,
            "No se detectó una columna de valor de cotización; se omitió este análisis.",
            &note_format(),
        )?;
        *row += 2;
        return Ok(());
    };

    write_header_row(worksheet, *row, &["Métrica", "Resultado"])?;
    *row += 1;

    let rows = [
        "Leads con valor de cotización",
        "Leads sin valor de cotización",
        "Leads con valor no reconocido",
        "Suma de valores de los leads",
        "Promedio de valor por lead",
    ];

    for (index, label) in rows.iter().enumerate() {
        worksheet.write_string(*row, 0, *label)?;
        if let Some(filter) = filter {
            let layout = &filter.layout;
            let valid = layout.sumif(layout.estimated_valid_col);
            let sum = layout.sumif(layout.estimated_sum_col);
            let (formula, cached) = match index {
                0 => (format!("={valid}"), estimated.valid_count.to_string()),
                1 => (
                    format!("={}", layout.sumif(layout.estimated_empty_col)),
                    estimated.empty_count.to_string(),
                ),
                2 => (
                    format!("={}", layout.sumif(layout.estimated_invalid_col)),
                    estimated.invalid_count.to_string(),
                ),
                3 => (
                    format!("=IF({valid}=0,\"Sin datos\",{sum})"),
                    estimated
                        .sum
                        .map(|value| value.to_string())
                        .unwrap_or_else(|| "Sin datos".to_string()),
                ),
                _ => (
                    format!("=IF({valid}=0,\"Sin datos\",{sum}/{valid})"),
                    estimated
                        .average
                        .map(|value| value.to_string())
                        .unwrap_or_else(|| "Sin datos".to_string()),
                ),
            };
            let format = if index < 3 {
                count_format()
            } else {
                decimal_format()
            };
            write_formula_cell(worksheet, *row, 1, &formula, &cached, &format)?;
        } else {
            match index {
                0 => {
                    worksheet.write_number_with_format(
                        *row,
                        1,
                        estimated.valid_count as f64,
                        &count_format(),
                    )?;
                }
                1 => {
                    worksheet.write_number_with_format(
                        *row,
                        1,
                        estimated.empty_count as f64,
                        &count_format(),
                    )?;
                }
                2 => {
                    worksheet.write_number_with_format(
                        *row,
                        1,
                        estimated.invalid_count as f64,
                        &count_format(),
                    )?;
                }
                3 => match estimated.sum {
                    Some(sum) => {
                        worksheet.write_number_with_format(*row, 1, sum, &decimal_format())?;
                    }
                    None => {
                        worksheet.write_string_with_format(*row, 1, "Sin datos", &note_format())?;
                    }
                },
                _ => match estimated.average {
                    Some(average) => {
                        worksheet.write_number_with_format(*row, 1, average, &decimal_format())?;
                    }
                    None => {
                        worksheet.write_string_with_format(*row, 1, "Sin datos", &note_format())?;
                    }
                },
            }
        }
        *row += 1;
    }

    *row += 1;
    write_estimated_value_help(worksheet, row, &estimated.invalid_samples, 3)?;
    worksheet.merge_range(
        *row,
        0,
        *row,
        3,
        "El valor de cotización proviene de la columna de valor de cotización del CSV y no representa facturación real.",
        &note_format(),
    )?;
    *row += 2;
    Ok(())
}
fn headers_support_excel_table(headers: &[String]) -> bool {
    if headers.is_empty() {
        return false;
    }

    let mut seen = HashSet::new();
    for header in headers {
        let trimmed = header.trim();
        if trimmed.is_empty() || trimmed.contains('[') || trimmed.contains(']') {
            return false;
        }
        if !seen.insert(trimmed.to_lowercase()) {
            return false;
        }
    }
    true
}

fn column_display_width(headers: &[String], rows: &[Vec<String>], column: usize) -> f64 {
    let mut max_length = headers
        .get(column)
        .map(|header| header.chars().count())
        .unwrap_or(10);

    for row in rows.iter().take(100) {
        if let Some(value) = row.get(column) {
            max_length = max_length.max(value.chars().count());
        }
    }

    ((max_length + 2) as f64).clamp(10.0, 48.0)
}

fn write_raw_data(workbook: &mut Workbook, data: &ReportData<'_>) -> Result<(), ReportError> {
    let worksheet = workbook.add_worksheet();
    worksheet.set_name(RAW_SHEET)?;
    worksheet.set_tab_color(Color::RGB(0x475569));

    let column_count = data.headers.len();
    if column_count == 0 {
        worksheet.merge_range(
            0,
            0,
            0,
            3,
            "No se detectaron encabezados en el CSV; no hay datos RAW para mostrar.",
            &note_format(),
        )?;
        worksheet.set_zoom(85);
        return Ok(());
    }

    // RAW preserves the cleaned values as text. This keeps leading zeros,
    // original date formats and identifiers intact; typed dates live in the
    // Seguimiento sheet.
    for (row_offset, values) in data.rows.iter().enumerate() {
        let excel_row = (row_offset + 1) as u32;
        for column in 0..column_count {
            let value = values.get(column).map(String::as_str).unwrap_or("");
            worksheet.write_string(excel_row, column as u16, value)?;
        }
    }

    let mut table_written = false;
    if headers_support_excel_table(data.headers) && !data.rows.is_empty() {
        let columns: Vec<TableColumn> = data
            .headers
            .iter()
            .map(|header| TableColumn::new().set_header(header.trim()))
            .collect();
        let table = Table::new().set_columns(&columns);
        if worksheet
            .add_table(
                0,
                0,
                data.rows.len() as u32,
                (column_count - 1) as u16,
                &table,
            )
            .is_ok()
        {
            table_written = true;
        }
    }

    if !table_written {
        for (column, header) in data.headers.iter().enumerate() {
            worksheet.write_string_with_format(0, column as u16, header, &header_format())?;
        }
        if !data.rows.is_empty() {
            worksheet.autofilter(0, 0, data.rows.len() as u32, (column_count - 1) as u16)?;
        }
    }

    for column in 0..column_count {
        worksheet.set_column_width(
            column as u16,
            column_display_width(data.headers, data.rows, column),
        )?;
    }

    if !data.rows.is_empty() {
        worksheet.set_freeze_panes(1, 0)?;
    } else {
        worksheet.merge_range(
            1,
            0,
            1,
            3,
            "No quedaron registros después de aplicar la limpieza.",
            &note_format(),
        )?;
    }

    worksheet.set_zoom(85);
    Ok(())
}

fn column_index(headers: &[String], header: Option<&str>) -> Option<usize> {
    let target = header?;
    let target_key = normalize_header(target);
    headers
        .iter()
        .position(|candidate| normalize_header(candidate) == target_key)
}

struct FollowUpEntry<'a> {
    source_row: usize,
    values: &'a [String],
    parsed_dates: Vec<Option<NaiveDate>>,
    has_invalid_follow_up: bool,
    earliest: Option<NaiveDate>,
}

/// Builds header labels for date columns, disambiguating repeated aliases.
fn unique_date_headers(columns: &[DateColumn]) -> Vec<String> {
    let mut headers: Vec<String> = Vec::with_capacity(columns.len());
    for column in columns {
        let base = if headers.iter().any(|header| header == column.label) {
            column.header.trim()
        } else {
            column.label
        };
        let mut candidate = base.to_string();
        let mut suffix = 2;
        while headers
            .iter()
            .any(|header| header.eq_ignore_ascii_case(&candidate))
        {
            candidate = format!("{base} ({suffix})");
            suffix += 1;
        }
        headers.push(candidate);
    }
    headers
}

enum FollowUpColumn {
    RowNumber,
    Name(usize),
    Phone(usize),
    Email(usize),
    Status(usize),
    Priority(usize),
    Responsible(usize),
    Date(usize),
    Earliest,
    DateStatus,
}

fn write_reading_guide(
    workbook: &mut Workbook,
    metrics: &ReportMetrics,
) -> Result<(), ReportError> {
    let worksheet = workbook.add_worksheet();
    worksheet.set_name(GUIDE_SHEET)?;
    worksheet.set_tab_color(Color::RGB(0x64748B));
    worksheet.set_column_width(0, 26.0)?;
    worksheet.set_column_width(1, 58.0)?;
    worksheet.set_column_width(2, 58.0)?;

    let mut row = 0u32;
    worksheet.merge_range(
        row,
        0,
        row,
        2,
        "Guía de lectura del reporte",
        &title_format(),
    )?;
    row += 1;
    worksheet.merge_range(
        row,
        0,
        row,
        2,
        "Los indicadores se calculan solo sobre los registros incluidos después de la limpieza. Este reporte no representa facturación ni unidades vendidas.",
        &note_format(),
    )?;
    row += 2;

    worksheet.merge_range(
        row,
        0,
        row,
        2,
        "Cómo interpretar cada valor",
        &section_format(),
    )?;
    row += 1;
    write_header_row(
        worksheet,
        row,
        &["Concepto", "Qué significa", "Cómo se calcula o qué incluye"],
    )?;
    row += 1;

    for entry in build_report_guide(metrics, ReportGuideFormat::Spreadsheet) {
        worksheet.write_string_with_format(row, 0, entry.concept, &guide_concept_format())?;
        worksheet.write_string_with_format(row, 1, &entry.meaning, &guide_text_format())?;
        worksheet.write_string_with_format(row, 2, &entry.calculation, &guide_text_format())?;

        // Excel does not auto-fit wrapped rows on every viewer, so reserve
        // enough height for the longest of the two explanatory columns.
        let longest = entry
            .meaning
            .chars()
            .count()
            .max(entry.calculation.chars().count());
        let lines = (longest as f64 / 52.0).ceil().max(1.0);
        worksheet.set_row_height(row, 13.0 * lines + 4.0)?;
        row += 1;
    }

    row += 1;
    worksheet.merge_range(
        row,
        0,
        row,
        2,
        "Los leads sin valor de cotización nunca se suman como cero. Los valores no reconocidos se excluyen y se reportan en Advertencias y notas. El archivo CSV original no se modifica.",
        &note_format(),
    )?;

    worksheet.set_freeze_panes(4, 0)?;
    worksheet.set_zoom(90);
    Ok(())
}

fn write_follow_up(workbook: &mut Workbook, data: &ReportData<'_>) -> Result<(), ReportError> {
    let worksheet = workbook.add_worksheet();
    worksheet.set_name(FOLLOW_UP_SHEET)?;
    worksheet.set_tab_color(Color::RGB(0x7C3AED));

    let date_columns = detect_date_columns(data.headers);
    let has_follow_up_columns = date_columns.iter().any(|column| column.role.is_follow_up());
    let date_headers = unique_date_headers(&date_columns);
    let contacts = detect_contact_columns(data.headers);
    let status_index = column_index(
        data.headers,
        data.metrics.detected_columns.status.as_deref(),
    );
    let priority_index = column_index(
        data.headers,
        data.metrics.detected_columns.priority.as_deref(),
    );

    let mut entries: Vec<FollowUpEntry<'_>> = Vec::new();
    for (index, row) in data.rows.iter().enumerate() {
        let status_raw = status_index
            .and_then(|column| row.get(column))
            .map(String::as_str)
            .unwrap_or("");
        let is_conversion = status_index.is_some()
            && dimension_bucket(&data.metrics.status, status_raw)
                .map(|bucket| bucket.is_conversion)
                .unwrap_or(false);
        if is_conversion {
            continue;
        }

        let mut parsed_dates = Vec::with_capacity(date_columns.len());
        let mut has_invalid_follow_up = false;
        let mut earliest: Option<NaiveDate> = None;

        for column in &date_columns {
            let raw = row.get(column.index).map(String::as_str).unwrap_or("");
            let parsed = parse_date(raw);
            if column.role.is_follow_up() {
                if parsed.is_none() && !raw.trim().is_empty() {
                    has_invalid_follow_up = true;
                }
                if let Some(date) = parsed {
                    earliest = Some(match earliest {
                        Some(current) => current.min(date),
                        None => date,
                    });
                }
            }
            parsed_dates.push(parsed);
        }

        entries.push(FollowUpEntry {
            source_row: index + 1,
            values: row,
            parsed_dates,
            has_invalid_follow_up,
            earliest,
        });
    }

    entries.sort_by(|left, right| match (left.earliest, right.earliest) {
        (Some(left_date), Some(right_date)) => left_date
            .cmp(&right_date)
            .then_with(|| left.source_row.cmp(&right.source_row)),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => left.source_row.cmp(&right.source_row),
    });

    let with_date = entries
        .iter()
        .filter(|entry| entry.earliest.is_some() && !entry.has_invalid_follow_up)
        .count();
    let with_mixed = entries
        .iter()
        .filter(|entry| entry.earliest.is_some() && entry.has_invalid_follow_up)
        .count();
    let with_invalid = entries
        .iter()
        .filter(|entry| entry.earliest.is_none() && entry.has_invalid_follow_up)
        .count();
    let without_date = entries
        .iter()
        .filter(|entry| entry.earliest.is_none() && !entry.has_invalid_follow_up)
        .count();

    let mut row = 0u32;
    worksheet.merge_range(row, 0, row, 5, "Seguimiento", &title_format())?;
    row += 1;
    worksheet.merge_range(
        row,
        0,
        row,
        5,
        "Se listan los registros que no están marcados como venta. La fecha más próxima usa solo columnas de seguimiento y sirve únicamente para ordenar; no se infiere un estado de vencimiento.",
        &note_format(),
    )?;
    row += 1;

    let summary = if date_columns.is_empty() {
        format!(
            "Registros sin venta: {}. No se detectaron columnas de fecha; todos aparecen como «Sin fecha».",
            entries.len()
        )
    } else if !has_follow_up_columns {
        format!(
            "Registros sin venta: {}. No se detectaron columnas de seguimiento; las fechas de referencia se muestran solo como contexto y todos aparecen como «Sin fecha».",
            entries.len()
        )
    } else {
        format!(
            "Registros sin venta: {} · Con fecha: {} · Con fecha y valores no reconocidos: {} · Fecha inválida: {} · Sin fecha: {}",
            entries.len(),
            with_date,
            with_mixed,
            with_invalid,
            without_date
        )
    };
    worksheet.merge_range(row, 0, row, 5, &summary, &note_format())?;
    row += 2;

    let mut columns = vec![FollowUpColumn::RowNumber];
    if let Some(index) = contacts.name {
        columns.push(FollowUpColumn::Name(index));
    }
    if let Some(index) = contacts.phone {
        columns.push(FollowUpColumn::Phone(index));
    }
    if let Some(index) = contacts.email {
        columns.push(FollowUpColumn::Email(index));
    }
    if let Some(index) = status_index {
        columns.push(FollowUpColumn::Status(index));
    }
    if let Some(index) = priority_index {
        columns.push(FollowUpColumn::Priority(index));
    }
    if let Some(index) = contacts.responsible {
        columns.push(FollowUpColumn::Responsible(index));
    }
    for (position, _) in date_columns.iter().enumerate() {
        columns.push(FollowUpColumn::Date(position));
    }
    columns.push(FollowUpColumn::Earliest);
    columns.push(FollowUpColumn::DateStatus);

    let headers: Vec<&str> = columns
        .iter()
        .map(|column| match column {
            FollowUpColumn::RowNumber => "#",
            FollowUpColumn::Name(_) => "Nombre",
            FollowUpColumn::Phone(_) => "Teléfono",
            FollowUpColumn::Email(_) => "Email",
            FollowUpColumn::Status(_) => "Estatus",
            FollowUpColumn::Priority(_) => "Prioridad",
            FollowUpColumn::Responsible(_) => "Responsable",
            FollowUpColumn::Date(position) => date_headers[*position].as_str(),
            FollowUpColumn::Earliest => {
                if has_follow_up_columns {
                    "Fecha más próxima"
                } else {
                    "Fecha de seguimiento"
                }
            }
            FollowUpColumn::DateStatus => "Estado de fechas",
        })
        .collect();

    write_header_row(worksheet, row, &headers)?;
    let header_row = row;
    row += 1;

    for entry in &entries {
        for (column_index, column) in columns.iter().enumerate() {
            let excel_col = column_index as u16;
            match column {
                FollowUpColumn::RowNumber => {
                    worksheet.write_number(row, excel_col, entry.source_row as f64)?;
                }
                FollowUpColumn::Name(index)
                | FollowUpColumn::Phone(index)
                | FollowUpColumn::Email(index)
                | FollowUpColumn::Responsible(index) => {
                    let value = entry.values.get(*index).map(String::as_str).unwrap_or("");
                    worksheet.write_string(row, excel_col, value)?;
                }
                FollowUpColumn::Status(index) => {
                    let raw = entry.values.get(*index).map(String::as_str).unwrap_or("");
                    let label = dimension_label(&data.metrics.status, raw, MISSING_STATUS_LABEL);
                    if let Some(bucket) = dimension_bucket(&data.metrics.status, raw) {
                        worksheet.write_string_with_format(
                            row,
                            excel_col,
                            label,
                            &category_format(&bucket.color_hex),
                        )?;
                    } else {
                        worksheet.write_string(row, excel_col, label)?;
                    }
                }
                FollowUpColumn::Priority(index) => {
                    let raw = entry.values.get(*index).map(String::as_str).unwrap_or("");
                    let label = dimension_label(&data.metrics.priority, raw, MISSING_LABEL);
                    if let Some(bucket) = dimension_bucket(&data.metrics.priority, raw) {
                        worksheet.write_string_with_format(
                            row,
                            excel_col,
                            label,
                            &category_format(&bucket.color_hex),
                        )?;
                    } else {
                        worksheet.write_string(row, excel_col, label)?;
                    }
                }
                FollowUpColumn::Date(position) => {
                    let raw = entry
                        .values
                        .get(date_columns[*position].index)
                        .map(String::as_str)
                        .unwrap_or("");
                    let parsed = entry.parsed_dates.get(*position).copied().flatten();
                    match parsed {
                        Some(date) => {
                            worksheet.write_datetime_with_format(
                                row,
                                excel_col,
                                date,
                                &date_format(),
                            )?;
                        }
                        None if raw.trim().is_empty() => {
                            worksheet.write_string_with_format(
                                row,
                                excel_col,
                                "Sin fecha",
                                &note_format(),
                            )?;
                        }
                        None => {
                            worksheet.write_string_with_format(
                                row,
                                excel_col,
                                raw,
                                &danger_format(),
                            )?;
                        }
                    }
                }
                FollowUpColumn::Earliest => match entry.earliest {
                    Some(date) => {
                        worksheet.write_datetime_with_format(
                            row,
                            excel_col,
                            date,
                            &date_format(),
                        )?;
                    }
                    None => {
                        worksheet.write_string_with_format(
                            row,
                            excel_col,
                            "Sin fecha",
                            &note_format(),
                        )?;
                    }
                },
                FollowUpColumn::DateStatus => {
                    let status = match (entry.earliest.is_some(), entry.has_invalid_follow_up) {
                        (true, true) => "Con fecha y valores no reconocidos",
                        (true, false) => "Con fecha",
                        (false, true) => "Fecha inválida",
                        (false, false) => "Sin fecha",
                    };
                    worksheet.write_string(row, excel_col, status)?;
                }
            }
        }
        row += 1;
    }

    for (index, column) in columns.iter().enumerate() {
        let width = match column {
            FollowUpColumn::RowNumber => 6.0,
            FollowUpColumn::Name(_) => 26.0,
            FollowUpColumn::Phone(_) => 16.0,
            FollowUpColumn::Email(_) => 28.0,
            FollowUpColumn::Status(_) => 18.0,
            FollowUpColumn::Priority(_) => 16.0,
            FollowUpColumn::Responsible(_) => 20.0,
            FollowUpColumn::Date(_) => 15.0,
            FollowUpColumn::Earliest => 19.0,
            FollowUpColumn::DateStatus => 28.0,
        };
        worksheet.set_column_width(index as u16, width)?;
    }

    if entries.is_empty() {
        worksheet.merge_range(
            header_row + 1,
            0,
            header_row + 1,
            5,
            "No hay registros no convertidos con los filtros actuales.",
            &note_format(),
        )?;
    } else {
        worksheet.set_freeze_panes(header_row + 1, 0)?;
        worksheet.autofilter(
            header_row,
            0,
            header_row + entries.len() as u32,
            (columns.len() - 1) as u16,
        )?;
    }

    worksheet.set_zoom(90);
    Ok(())
}
