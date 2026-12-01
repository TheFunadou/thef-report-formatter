use crate::domain::metrics::{
    CategoryCount, DimensionBreakdown, GroupBreakdown, GroupCount, ReportMetrics, share_of_total,
};
use crate::domain::normalization::normalize_header;
use crate::domain::report::{
    COMMERCIAL_SHEET, DateColumn, FOLLOW_UP_SHEET, MISSING_LABEL, MISSING_STATUS_LABEL, RAW_SHEET,
    ReportError, SUMMARY_SHEET, date_range, detect_contact_columns, detect_date_columns,
    dimension_bucket, dimension_label, parse_date,
};
use crate::domain::report_data::ReportData;
use chrono::NaiveDate;
use rust_xlsxwriter::{
    Chart, ChartDataLabel, ChartDataLabelPosition, ChartFormat, ChartLegendPosition,
    ChartSolidFill, ChartType, Color, Format, FormatAlign, FormatBorder, Table, TableColumn,
    Workbook, Worksheet, XlsxError,
};
use std::cmp::Ordering;
use std::collections::HashSet;

const SIGNAL_COLOR: u32 = 0x14624C;
const INK_COLOR: u32 = 0x0F172A;
const MUTED_COLOR: u32 = 0x64748B;
const NEUTRAL_FILL: u32 = 0x9CA3AF;
const WARNING_COLOR: u32 = 0x92400E;
const DANGER_COLOR: u32 = 0xB91C1C;
const CHART_WIDTH: u32 = 430;
const CHART_HEIGHT: u32 = 250;
const CHART_DATA_SHEET: &str = "Auxiliar de gráficas";
const MAX_PIE_SLICES: usize = 10;

/// One KPI tile: label, optional number, fallback text, fill color and Excel
/// number format.
type KpiTile<'a> = (&'a str, Option<f64>, Option<&'a str>, u32, &'a str);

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
    let charts = ChartData::from_metrics(data.metrics);
    let ranges = chart_ranges(&charts);

    let mut workbook = Workbook::new();
    write_summary(&mut workbook, data, &charts, &ranges)?;
    write_commercial_analysis(&mut workbook, data, &charts, &ranges)?;
    write_follow_up(&mut workbook, data)?;
    write_raw_data(&mut workbook, data)?;

    // The helper sheet is fully hidden and only stores the aggregated series
    // that feed the charts. It is added last so the visible sheet order stays
    // Resumen, Análisis comercial, Seguimiento and Datos RAW.
    if !charts.is_empty() {
        write_chart_data(&mut workbook, &charts)?;
    }

    Ok(workbook.save_to_buffer()?)
}

#[derive(Debug, Clone)]
struct Slice {
    label: String,
    value: f64,
    color: Color,
}

#[derive(Debug, Default)]
struct PieData {
    title: &'static str,
    slices: Vec<Slice>,
}

#[derive(Debug, Default)]
struct ChartData {
    status: PieData,
    priority: PieData,
    responsible: Option<PieData>,
    estimated_by_status: Option<Vec<Slice>>,
}

impl ChartData {
    fn from_metrics(metrics: &ReportMetrics) -> Self {
        let status = PieData {
            title: "Estatus",
            slices: pie_slices_from_breakdown(&metrics.status),
        };
        let priority = PieData {
            title: "Prioridad",
            slices: pie_slices_from_breakdown(&metrics.priority),
        };

        let responsible = metrics
            .records_by_responsible
            .as_ref()
            .map(|groups| PieData {
                title: "Responsable",
                slices: group_pie_slices(
                    groups
                        .iter()
                        .enumerate()
                        .map(|(index, group)| Slice {
                            label: group.label.clone(),
                            value: group.total as f64,
                            color: Color::RGB(AGENT_PALETTE[index % AGENT_PALETTE.len()]),
                        })
                        .collect(),
                ),
            });

        let estimated_by_status = metrics.estimated_value_by_status.as_ref().map(|groups| {
            let mut slices: Vec<Slice> = groups
                .iter()
                .filter_map(|group| {
                    group.sum.map(|sum| Slice {
                        label: group.label.clone(),
                        value: sum,
                        color: parse_hex_color(&group.color_hex),
                    })
                })
                .collect();
            slices.sort_by(|left, right| {
                right
                    .value
                    .partial_cmp(&left.value)
                    .unwrap_or(Ordering::Equal)
                    .then_with(|| left.label.cmp(&right.label))
            });
            slices
        });

        Self {
            status,
            priority,
            responsible,
            estimated_by_status,
        }
    }

    fn is_empty(&self) -> bool {
        self.status.slices.is_empty()
            && self.priority.slices.is_empty()
            && self
                .responsible
                .as_ref()
                .is_none_or(|pie| pie.slices.is_empty())
            && self
                .estimated_by_status
                .as_ref()
                .is_none_or(|slices| slices.is_empty())
    }
}

fn pie_slices_from_breakdown(breakdown: &DimensionBreakdown) -> Vec<Slice> {
    group_pie_slices(
        breakdown
            .buckets
            .iter()
            .filter(|bucket| bucket.count > 0)
            .map(|bucket| Slice {
                label: bucket.label.clone(),
                value: bucket.count as f64,
                color: parse_hex_color(&bucket.color_hex),
            })
            .collect(),
    )
}

/// Sorts pie slices from largest to smallest and groups the smallest ones into
/// a single "Otras" slice when there are more than ten categories. Only the
/// chart is grouped; the tables keep every category untouched.
fn group_pie_slices(mut slices: Vec<Slice>) -> Vec<Slice> {
    slices.sort_by(|left, right| {
        right
            .value
            .partial_cmp(&left.value)
            .unwrap_or(Ordering::Equal)
            .then_with(|| left.label.cmp(&right.label))
    });

    if slices.len() > MAX_PIE_SLICES {
        let others: f64 = slices[MAX_PIE_SLICES - 1..]
            .iter()
            .map(|slice| slice.value)
            .sum();
        slices.truncate(MAX_PIE_SLICES - 1);
        slices.push(Slice {
            label: "Otras".to_string(),
            value: others,
            color: Color::RGB(NEUTRAL_FILL),
        });
    }

    slices
}

#[derive(Debug, Clone, Copy)]
struct ChartRange {
    first_row: u32,
    last_row: u32,
}

#[derive(Debug, Default)]
struct ChartRanges {
    status: Option<ChartRange>,
    priority: Option<ChartRange>,
    responsible: Option<ChartRange>,
    estimated_by_status: Option<ChartRange>,
}

fn chart_ranges(charts: &ChartData) -> ChartRanges {
    let mut row = 0u32;
    let mut next = |len: usize| -> Option<ChartRange> {
        if len == 0 {
            return None;
        }
        let first_row = row + 1;
        let last_row = first_row + len as u32 - 1;
        row = last_row + 2;
        Some(ChartRange {
            first_row,
            last_row,
        })
    };

    let status = next(charts.status.slices.len());
    let priority = next(charts.priority.slices.len());
    let responsible = next(
        charts
            .responsible
            .as_ref()
            .map(|pie| pie.slices.len())
            .unwrap_or(0),
    );
    let estimated_by_status = next(
        charts
            .estimated_by_status
            .as_ref()
            .map(Vec::len)
            .unwrap_or(0),
    );

    ChartRanges {
        status,
        priority,
        responsible,
        estimated_by_status,
    }
}

fn write_chart_data(workbook: &mut Workbook, charts: &ChartData) -> Result<(), ReportError> {
    let worksheet = workbook.add_worksheet();
    worksheet.set_name(CHART_DATA_SHEET)?;
    worksheet.set_hidden(true);
    worksheet.set_column_width(0, 28.0)?;
    worksheet.set_column_width(1, 14.0)?;

    let mut row = 0u32;
    for pie in [&charts.status, &charts.priority] {
        write_slice_block(worksheet, &mut row, pie.title, &pie.slices)?;
    }
    if let Some(pie) = &charts.responsible {
        write_slice_block(worksheet, &mut row, pie.title, &pie.slices)?;
    }
    if let Some(slices) = &charts.estimated_by_status {
        write_slice_block(worksheet, &mut row, "Valor estimado por estatus", slices)?;
    }

    Ok(())
}

fn write_slice_block(
    worksheet: &mut Worksheet,
    row: &mut u32,
    title: &str,
    slices: &[Slice],
) -> Result<(), XlsxError> {
    worksheet.write_string_with_format(*row, 0, title, &section_format())?;
    worksheet.write_string_with_format(*row, 1, "Valor", &header_format())?;
    *row += 1;

    for slice in slices {
        worksheet.write_string(*row, 0, &slice.label)?;
        worksheet.write_number(*row, 1, slice.value)?;
        *row += 1;
    }

    *row += 1;
    Ok(())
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

fn group_chart(
    title: &str,
    sheet: &str,
    first_row: u32,
    last_row: u32,
    category_col: u16,
    value_col: u16,
) -> Chart {
    let mut chart = Chart::new(ChartType::Bar);
    chart.title().set_name(title);
    chart
        .add_series()
        .set_name(title)
        .set_categories((sheet, first_row, category_col, last_row, category_col))
        .set_values((sheet, first_row, value_col, last_row, value_col))
        .set_format(
            ChartFormat::new()
                .set_solid_fill(ChartSolidFill::new().set_color(Color::RGB(SIGNAL_COLOR))),
        )
        .set_data_label(&value_data_label());
    chart.legend().set_hidden();
    chart.x_axis().set_major_gridlines(true);
    chart.set_width(CHART_WIDTH).set_height(CHART_HEIGHT);
    chart
}

fn dimension_chart(
    title: &str,
    sheet: &str,
    first_row: u32,
    last_row: u32,
    buckets: &[CategoryCount],
) -> Chart {
    let colors: Vec<Color> = buckets
        .iter()
        .map(|bucket| parse_hex_color(&bucket.color_hex))
        .collect();

    let mut chart = Chart::new(ChartType::Bar);
    chart.title().set_name(title);
    chart
        .add_series()
        .set_name("Registros")
        .set_categories((sheet, first_row, 0, last_row, 0))
        .set_values((sheet, first_row, 1, last_row, 1))
        .set_point_colors(&colors)
        .set_data_label(&value_data_label());
    chart.legend().set_hidden();
    chart.x_axis().set_major_gridlines(true);
    chart.set_width(CHART_WIDTH).set_height(CHART_HEIGHT);
    chart
}

fn pie_chart(title: &str, range: ChartRange, colors: &[Color]) -> Chart {
    let mut labels = ChartDataLabel::new();
    labels.show_percentage();
    labels.set_position(ChartDataLabelPosition::OutsideEnd);

    let mut chart = Chart::new(ChartType::Pie);
    chart.title().set_name(title);
    chart
        .add_series()
        .set_name("Registros")
        .set_categories((CHART_DATA_SHEET, range.first_row, 0, range.last_row, 0))
        .set_values((CHART_DATA_SHEET, range.first_row, 1, range.last_row, 1))
        .set_point_colors(colors)
        .set_data_label(&labels);
    chart.legend().set_position(ChartLegendPosition::Right);
    chart.set_width(CHART_WIDTH).set_height(CHART_HEIGHT);
    chart
}

fn estimated_value_chart(range: ChartRange, colors: &[Color]) -> Chart {
    let mut labels = ChartDataLabel::new();
    labels.show_value();
    labels.set_num_format("#,##0.00");

    let mut chart = Chart::new(ChartType::Bar);
    chart.title().set_name("Valor estimado por estatus");
    chart
        .add_series()
        .set_name("Valor estimado")
        .set_categories((CHART_DATA_SHEET, range.first_row, 0, range.last_row, 0))
        .set_values((CHART_DATA_SHEET, range.first_row, 1, range.last_row, 1))
        .set_point_colors(colors)
        .set_data_label(&labels);
    chart.legend().set_hidden();
    chart.x_axis().set_major_gridlines(true);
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
    number: Option<f64>,
    fallback_text: Option<&str>,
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

    match (number, fallback_text) {
        (Some(value), _) => {
            worksheet.write_number_with_format(
                row + 1,
                first_col,
                value,
                &kpi_value_format(fill, number_format),
            )?;
        }
        (None, Some(text)) => {
            worksheet.write_string_with_format(
                row + 1,
                first_col,
                text,
                &kpi_value_format(fill, number_format),
            )?;
        }
        (None, None) => {}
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

fn write_summary(
    workbook: &mut Workbook,
    data: &ReportData<'_>,
    charts: &ChartData,
    ranges: &ChartRanges,
) -> Result<(), ReportError> {
    let worksheet = workbook.add_worksheet();
    worksheet.set_name(SUMMARY_SHEET)?;
    worksheet.set_tab_color(Color::RGB(SIGNAL_COLOR));
    worksheet.set_column_width(0, 24.0)?;
    worksheet.set_column_range_width(1, 7, 14.0)?;

    let date_columns = detect_date_columns(data.headers);
    let period = date_range(data.rows, &date_columns);

    let mut row = 0u32;
    worksheet.merge_range(row, 0, row, 7, "Reporte comercial", &title_format())?;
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

    // KPI band: four prominent tiles instead of single-value charts.
    row += 1;
    let estimated = data.metrics.estimated_value.as_ref();
    let estimated_sum = estimated.and_then(|value| value.sum);
    let estimated_fallback = if estimated.is_none() {
        "Sin columna"
    } else if estimated_sum.is_none() {
        "Sin datos válidos"
    } else {
        ""
    };

    let tiles: [KpiTile<'_>; 4] = [
        (
            "Total de leads",
            Some(data.metrics.total_records as f64),
            None,
            0xF1F5F9,
            "#,##0",
        ),
        (
            "Conversiones",
            Some(data.metrics.conversion_records as f64),
            None,
            0xECFDF5,
            "#,##0",
        ),
        (
            "Tasa de conversión",
            data.metrics.conversion_rate.map(|rate| rate / 100.0),
            Some("Sin datos"),
            0xEFF6FF,
            "0.0%",
        ),
        (
            "Valor estimado total",
            estimated_sum,
            Some(estimated_fallback),
            0xFFFBEB,
            "#,##0.00",
        ),
    ];

    for (index, (label, number, fallback, fill, number_format)) in tiles.iter().enumerate() {
        let first_col = (index as u16) * 2;
        write_kpi_tile(
            worksheet,
            row,
            first_col,
            first_col + 1,
            label,
            *number,
            *fallback,
            *fill,
            number_format,
        )?;
    }
    worksheet.set_row_height(row, 18.0)?;
    worksheet.set_row_height(row + 1, 30.0)?;
    row += 2;

    worksheet.merge_range(
        row,
        0,
        row,
        7,
        &format!(
            "La tasa se calcula sobre {} registro(s) incluido(s). Una conversión es un registro marcado como venta; no equivale a unidades vendidas ni confirma facturación.",
            data.metrics.total_records
        ),
        &note_format(),
    )?;
    row += 2;

    write_estimated_value_section(worksheet, &mut row, data.metrics, charts, ranges)?;

    // One table and chart per dimension.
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

        for bucket in &breakdown.buckets {
            worksheet.write_string_with_format(
                row,
                0,
                &bucket.label,
                &category_format(&bucket.color_hex),
            )?;
            worksheet.write_number_with_format(row, 1, bucket.count as f64, &count_format())?;
            worksheet.write_number_with_format(
                row,
                2,
                bucket.count as f64 / denominator,
                &percent_format(),
            )?;
            row += 1;
        }
        let last_data_row = row.saturating_sub(1);

        worksheet.write_string_with_format(row, 0, "Total", &total_format())?;
        worksheet.write_number_with_format(row, 1, total as f64, &count_format())?;
        let total_percent = if total == 0 { 0.0 } else { 1.0 };
        worksheet.write_number_with_format(row, 2, total_percent, &percent_format())?;
        row += 1;

        if first_data_row <= last_data_row && total > 0 {
            match title {
                "Estatus" => {
                    if let (Some(range), false) = (ranges.status, charts.status.slices.is_empty()) {
                        let colors: Vec<Color> = charts
                            .status
                            .slices
                            .iter()
                            .map(|slice| slice.color)
                            .collect();
                        let chart = pie_chart("Leads por estatus", range, &colors);
                        worksheet.insert_chart_with_offset(section_row, 4, &chart, 8, 8)?;
                    }
                }
                "Prioridad" => {
                    if let (Some(range), false) =
                        (ranges.priority, charts.priority.slices.is_empty())
                    {
                        let colors: Vec<Color> = charts
                            .priority
                            .slices
                            .iter()
                            .map(|slice| slice.color)
                            .collect();
                        let chart = pie_chart("Leads por prioridad", range, &colors);
                        worksheet.insert_chart_with_offset(section_row, 4, &chart, 8, 8)?;
                    }
                }
                _ => {
                    let chart = dimension_chart(
                        &format!("{} por registros", title),
                        SUMMARY_SHEET,
                        first_data_row,
                        last_data_row,
                        &breakdown.buckets,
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
    charts: &ChartData,
    ranges: &ChartRanges,
) -> Result<(), ReportError> {
    worksheet.merge_range(*row, 0, *row, 4, "Valor estimado", &section_format())?;
    *row += 1;

    let Some(estimated) = &metrics.estimated_value else {
        worksheet.merge_range(
            *row,
            0,
            *row,
            4,
            "No se detectó una columna de valor estimado; se omitió este análisis.",
            &note_format(),
        )?;
        *row += 2;
        return Ok(());
    };

    write_header_row(worksheet, *row, &["Métrica", "Valor", "Registros"])?;
    *row += 1;

    let metric_rows: [(&str, Option<f64>, usize); 4] = [
        (
            "Suma de valores válidos",
            estimated.sum,
            estimated.valid_count,
        ),
        (
            "Promedio de valores válidos",
            estimated.average,
            estimated.valid_count,
        ),
        ("Valores vacíos", None, estimated.empty_count),
        ("Valores inválidos", None, estimated.invalid_count),
    ];
    for (label, value, count) in metric_rows {
        worksheet.write_string(*row, 0, label)?;
        match value {
            Some(value) => {
                worksheet.write_number_with_format(*row, 1, value, &decimal_format())?;
            }
            None => {
                worksheet.write_string_with_format(*row, 1, "—", &note_format())?;
            }
        }
        worksheet.write_number_with_format(*row, 2, count as f64, &count_format())?;
        *row += 1;
    }

    worksheet.merge_range(
        *row,
        0,
        *row,
        4,
        "Un valor vacío no se cuenta como cero. La suma usa solo valores numéricos válidos del CSV.",
        &note_format(),
    )?;
    *row += 2;

    let Some(by_status) = metrics.estimated_value_by_status.as_deref() else {
        worksheet.merge_range(
            *row,
            0,
            *row,
            4,
            "No se detectó la columna de estatus; se omitió el desglose del valor estimado.",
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
            "No hay registros con estatus para desglosar el valor estimado.",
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
        "Valor estimado por estatus",
        &section_format(),
    )?;
    *row += 1;
    write_header_row(
        worksheet,
        *row,
        &["Estatus", "Suma", "Válidos", "Vacíos", "Inválidos"],
    )?;
    *row += 1;

    for group in by_status {
        worksheet.write_string_with_format(
            *row,
            0,
            &group.label,
            &category_format(&group.color_hex),
        )?;
        worksheet.write_number_with_format(*row, 1, group.sum.unwrap_or(0.0), &decimal_format())?;
        worksheet.write_number_with_format(*row, 2, group.valid_count as f64, &count_format())?;
        worksheet.write_number_with_format(*row, 3, group.empty_count as f64, &count_format())?;
        worksheet.write_number_with_format(*row, 4, group.invalid_count as f64, &count_format())?;
        *row += 1;
    }

    let total_sum: f64 = by_status.iter().filter_map(|group| group.sum).sum();
    worksheet.write_string_with_format(*row, 0, "Total", &total_format())?;
    worksheet.write_number_with_format(*row, 1, total_sum, &decimal_format())?;
    worksheet.write_number_with_format(
        *row,
        2,
        by_status
            .iter()
            .map(|group| group.valid_count)
            .sum::<usize>() as f64,
        &count_format(),
    )?;
    worksheet.write_number_with_format(
        *row,
        3,
        by_status
            .iter()
            .map(|group| group.empty_count)
            .sum::<usize>() as f64,
        &count_format(),
    )?;
    worksheet.write_number_with_format(
        *row,
        4,
        by_status
            .iter()
            .map(|group| group.invalid_count)
            .sum::<usize>() as f64,
        &count_format(),
    )?;
    *row += 1;

    worksheet.merge_range(
        *row,
        0,
        *row,
        4,
        "Si no hubo valores válidos se muestra 0.00; un valor vacío no se cuenta como cero del CRM.",
        &note_format(),
    )?;
    *row += 1;

    match (
        ranges.estimated_by_status,
        charts.estimated_by_status.as_ref(),
    ) {
        (Some(range), Some(slices)) if !slices.is_empty() => {
            let colors: Vec<Color> = slices.iter().map(|slice| slice.color).collect();
            let chart = estimated_value_chart(range, &colors);
            worksheet.insert_chart_with_offset(section_row, 6, &chart, 8, 8)?;
        }
        _ => {
            worksheet.merge_range(
                *row,
                0,
                *row,
                4,
                "No hay valores válidos por estatus; no se dibujó la gráfica.",
                &note_format(),
            )?;
            *row += 1;
        }
    }

    *row += 1;
    Ok(())
}

fn write_commercial_analysis(
    workbook: &mut Workbook,
    data: &ReportData<'_>,
    charts: &ChartData,
    ranges: &ChartRanges,
) -> Result<(), ReportError> {
    let worksheet = workbook.add_worksheet();
    worksheet.set_name(COMMERCIAL_SHEET)?;
    worksheet.set_tab_color(Color::RGB(0x0E7490));
    worksheet.set_column_width(0, 30.0)?;
    worksheet.set_column_range_width(1, 5, 14.0)?;
    worksheet.set_column_range_width(6, 12, 12.0)?;

    let mut row = 0u32;
    worksheet.merge_range(row, 0, row, 5, "Análisis comercial", &title_format())?;
    row += 1;
    worksheet.merge_range(
        row,
        0,
        row,
        5,
        "Los cruces cuentan registros, no unidades vendidas. Las conversiones solo incluyen estatus marcados como venta en Configuración.",
        &note_format(),
    )?;
    row += 2;

    write_responsible_leads(worksheet, &mut row, data.metrics, charts, ranges)?;
    write_group_section(
        worksheet,
        &mut row,
        "Compras por producto",
        data.metrics.conversions_by_product.as_deref(),
        true,
    )?;
    write_group_section(
        worksheet,
        &mut row,
        "Compras por origen",
        data.metrics.conversions_by_source.as_deref(),
        false,
    )?;
    write_group_section(
        worksheet,
        &mut row,
        "Compras por medio",
        data.metrics.conversions_by_medium.as_deref(),
        false,
    )?;
    write_group_section(
        worksheet,
        &mut row,
        "Compras por prioridad",
        data.metrics.conversions_by_priority.as_deref(),
        false,
    )?;

    write_matrix(
        worksheet,
        &mut row,
        "Estatus por responsable",
        &data.metrics.status,
        data.metrics.status_by_responsible.as_deref(),
    )?;
    write_matrix(
        worksheet,
        &mut row,
        "Prioridad por responsable",
        &data.metrics.priority,
        data.metrics.priority_by_responsible.as_deref(),
    )?;

    write_estimated_value(worksheet, &mut row, data.metrics)?;

    worksheet.set_zoom(85);
    Ok(())
}

fn write_responsible_leads(
    worksheet: &mut Worksheet,
    row: &mut u32,
    metrics: &ReportMetrics,
    charts: &ChartData,
    ranges: &ChartRanges,
) -> Result<(), ReportError> {
    let section_row = *row;
    worksheet.merge_range(*row, 0, *row, 4, "Leads por responsable", &section_format())?;
    *row += 1;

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
        &["Responsable", "Leads", "Conversiones", "% del total"],
    )?;
    *row += 1;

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

    if total_leads > 0
        && let (Some(range), Some(pie)) = (ranges.responsible, charts.responsible.as_ref())
        && !pie.slices.is_empty()
    {
        let colors: Vec<Color> = pie.slices.iter().map(|slice| slice.color).collect();
        let chart = pie_chart("Leads por responsable", range, &colors);
        worksheet.insert_chart_with_offset(section_row, 5, &chart, 8, 8)?;
    }

    *row += 1;
    Ok(())
}

fn write_group_section(
    worksheet: &mut Worksheet,
    row: &mut u32,
    title: &str,
    groups: Option<&[GroupCount]>,
    with_chart: bool,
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
        &["Grupo", "Registros", "Conversiones", "% del total"],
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
            share_of_total(group.conversions, total_conversions),
            &percent_format(),
        )?;
        *row += 1;
    }
    let last_data_row = *row - 1;

    worksheet.write_string_with_format(*row, 0, "Total", &total_format())?;
    worksheet.write_number_with_format(*row, 1, total_records as f64, &count_format())?;
    worksheet.write_number_with_format(*row, 2, total_conversions as f64, &count_format())?;
    worksheet.write_number_with_format(
        *row,
        3,
        share_of_total(total_conversions, total_conversions),
        &percent_format(),
    )?;
    *row += 1;

    worksheet.merge_range(
        *row,
        0,
        *row,
        4,
        "El porcentaje representa la participación de cada grupo sobre el total de conversiones de esta sección.",
        &note_format(),
    )?;
    *row += 1;

    if with_chart {
        let chart = group_chart(title, COMMERCIAL_SHEET, first_data_row, last_data_row, 0, 2);
        worksheet.insert_chart_with_offset(section_row, 5, &chart, 8, 8)?;
    }

    *row += 1;
    Ok(())
}

fn write_matrix(
    worksheet: &mut Worksheet,
    row: &mut u32,
    title: &str,
    breakdown: &DimensionBreakdown,
    groups: Option<&[GroupBreakdown]>,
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

    for group in groups {
        worksheet.write_string(*row, 0, &group.label)?;
        for (index, bucket) in breakdown.buckets.iter().enumerate() {
            let count = group
                .buckets
                .iter()
                .find(|candidate| candidate.key == bucket.key)
                .map(|candidate| candidate.count)
                .unwrap_or(0);
            worksheet.write_number_with_format(
                *row,
                (index + 1) as u16,
                count as f64,
                &count_format(),
            )?;
        }
        worksheet.write_number_with_format(
            *row,
            total_column,
            group.total as f64,
            &count_format(),
        )?;
        *row += 1;
    }

    worksheet.write_string_with_format(*row, 0, "Total", &total_format())?;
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
    worksheet.write_number_with_format(*row, total_column, grand_total as f64, &count_format())?;
    *row += 2;
    Ok(())
}

fn write_estimated_value(
    worksheet: &mut Worksheet,
    row: &mut u32,
    metrics: &ReportMetrics,
) -> Result<(), ReportError> {
    worksheet.merge_range(*row, 0, *row, 3, "Valor estimado", &section_format())?;
    *row += 1;

    let Some(estimated) = &metrics.estimated_value else {
        worksheet.merge_range(
            *row,
            0,
            *row,
            3,
            "No se detectó una columna de valor estimado; se omitió este análisis.",
            &note_format(),
        )?;
        *row += 2;
        return Ok(());
    };

    write_header_row(worksheet, *row, &["Métrica", "Valor"])?;
    *row += 1;

    worksheet.write_string(*row, 0, "Registros con valor válido")?;
    worksheet.write_number_with_format(*row, 1, estimated.valid_count as f64, &count_format())?;
    *row += 1;
    worksheet.write_string(*row, 0, "Registros con valor vacío")?;
    worksheet.write_number_with_format(*row, 1, estimated.empty_count as f64, &count_format())?;
    *row += 1;
    worksheet.write_string(*row, 0, "Registros con valor inválido")?;
    worksheet.write_number_with_format(*row, 1, estimated.invalid_count as f64, &count_format())?;
    *row += 1;
    worksheet.write_string(*row, 0, "Suma de valores válidos")?;
    if let Some(sum) = estimated.sum {
        worksheet.write_number_with_format(*row, 1, sum, &decimal_format())?;
    } else {
        worksheet.write_string_with_format(*row, 1, "Sin datos", &note_format())?;
    }
    *row += 1;
    worksheet.write_string(*row, 0, "Promedio de valores válidos")?;
    if let Some(average) = estimated.average {
        worksheet.write_number_with_format(*row, 1, average, &decimal_format())?;
    } else {
        worksheet.write_string_with_format(*row, 1, "Sin datos", &note_format())?;
    }
    *row += 1;

    worksheet.merge_range(
        *row,
        0,
        *row,
        3,
        "El valor estimado proviene del CSV y no representa facturación real. Un valor vacío no se cuenta como cero.",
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
        "Se listan los registros que no están marcados como conversión. La fecha más próxima usa solo columnas de seguimiento y sirve únicamente para ordenar; no se infiere un estado de vencimiento.",
        &note_format(),
    )?;
    row += 1;

    let summary = if date_columns.is_empty() {
        format!(
            "Registros no convertidos: {}. No se detectaron columnas de fecha; todos aparecen como «Sin fecha».",
            entries.len()
        )
    } else if !has_follow_up_columns {
        format!(
            "Registros no convertidos: {}. No se detectaron columnas de seguimiento; las fechas de referencia se muestran solo como contexto y todos aparecen como «Sin fecha».",
            entries.len()
        )
    } else {
        format!(
            "Registros no convertidos: {} · Con fecha: {} · Con fecha y valores inválidos: {} · Fecha inválida: {} · Sin fecha: {}",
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
                        (true, true) => "Con fecha y valores inválidos",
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
