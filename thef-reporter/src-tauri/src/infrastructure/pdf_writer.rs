use crate::domain::metrics::{
    DimensionBreakdown, ReportMetrics, ResponsibleBucketCount, ResponsibleDetail,
};
use crate::domain::report::{
    MISSING_LABEL, MISSING_STATUS_LABEL, ReportError, date_range, detect_date_columns,
};
use crate::domain::report_data::ReportData;
use crate::domain::report_guide::{
    EMPTY_VALUE_NOTE, INVALID_VALUE_NOTE, ReportGuideFormat, VALID_VALUE_NOTE, build_report_guide,
    quoted_samples,
};
use printpdf::{
    BuiltinFont, Color, LinePoint, Mm, Op, PaintMode, PdfDocument, PdfFontHandle, PdfPage,
    PdfSaveOptions, Point, Polygon, PolygonRing, Pt, Rect, Rgb, TextItem, WindingOrder,
};
use std::cmp::Ordering;

const PAGE_WIDTH: f32 = 210.0;
const PAGE_HEIGHT: f32 = 297.0;
const MARGIN: f32 = 18.0;
const CONTENT_WIDTH: f32 = PAGE_WIDTH - 2.0 * MARGIN;
const CONTENT_BOTTOM: f32 = 24.0;
const FOOTER_Y: f32 = 10.0;
const MAX_CHART_SLICES: usize = 10;

const INK: (f32, f32, f32) = (0.063, 0.11, 0.133);
const MUTED: (f32, f32, f32) = (0.392, 0.482, 0.518);
const SIGNAL: (f32, f32, f32) = (0.078, 0.384, 0.298);
const PAPER: (f32, f32, f32) = (0.957, 0.957, 0.941);
const LINE: (f32, f32, f32) = (0.843, 0.871, 0.867);
const NEUTRAL: (f32, f32, f32) = (0.612, 0.639, 0.686);
const WHITE: (f32, f32, f32) = (1.0, 1.0, 1.0);
const WARNING: (f32, f32, f32) = (0.573, 0.251, 0.055);

const AGENT_PALETTE: [(f32, f32, f32); 10] = [
    (0.078, 0.384, 0.298),
    (0.055, 0.455, 0.565),
    (0.486, 0.227, 0.929),
    (0.761, 0.255, 0.047),
    (0.706, 0.325, 0.035),
    (0.745, 0.071, 0.235),
    (0.302, 0.486, 0.059),
    (0.114, 0.306, 0.847),
    (0.576, 0.2, 0.918),
    (0.059, 0.463, 0.431),
];

/// One PDF KPI card: label, optional rendered value, fallback and fill color.
type KpiCard<'a> = (&'a str, Option<String>, &'a str, (f32, f32, f32));

#[derive(Debug, Clone)]
struct Slice {
    label: String,
    value: f64,
    color: (f32, f32, f32),
}

/// Builds the executive PDF in memory so the command can write it atomically.
///
/// The PDF intentionally contains only aggregates: no RAW rows, phone numbers,
/// emails or names. It is always light-themed, independent of the app theme.
pub fn build_pdf_report(data: &ReportData<'_>) -> Result<Vec<u8>, ReportError> {
    let mut builder = PdfReportBuilder::new(data.source_file_name, data.report_title);

    builder.write_cover(data);
    builder.write_kpi_band(data.metrics);
    builder.write_privacy_note();

    let status_slices = breakdown_slices(&data.metrics.status);
    let priority_slices = breakdown_slices(&data.metrics.priority);
    let responsible_slices = data
        .metrics
        .records_by_responsible
        .as_ref()
        .map(|groups| {
            group_slices(
                groups
                    .iter()
                    .enumerate()
                    .map(|(index, group)| Slice {
                        label: group.label.clone(),
                        value: group.total as f64,
                        color: AGENT_PALETTE[index % AGENT_PALETTE.len()],
                    })
                    .collect(),
            )
        })
        .unwrap_or_default();

    if data.metrics.total_records == 0 {
        builder.write_empty_state();
    } else {
        builder.write_pie_pair(
            "Leads por estatus",
            &status_slices,
            "Leads por prioridad",
            &priority_slices,
        );
        builder.write_breakdown_table(
            "Leads por estatus",
            &data.metrics.status,
            MISSING_STATUS_LABEL,
        );
        builder.write_breakdown_table("Leads por prioridad", &data.metrics.priority, MISSING_LABEL);
        builder.write_breakdown_table("Leads por origen", &data.metrics.source, MISSING_LABEL);
        builder.write_breakdown_table("Leads por medio", &data.metrics.medium, MISSING_LABEL);
        builder.write_estimated_value_section(data.metrics);

        builder.write_responsible_section(data.metrics, &responsible_slices);
        builder.write_responsible_details(data.metrics);
        builder.write_reading_guide(data.metrics);
    }

    builder.write_warnings(data);
    builder.write_closing_note();

    let mut warnings = Vec::new();
    let bytes = builder.finish(&mut warnings);
    Ok(bytes)
}

fn parse_hex_color(hex: &str) -> (f32, f32, f32) {
    let cleaned = hex.trim().trim_start_matches('#');
    if cleaned.len() == 6
        && let Ok(value) = u32::from_str_radix(cleaned, 16)
    {
        return (
            ((value >> 16) & 0xFF) as f32 / 255.0,
            ((value >> 8) & 0xFF) as f32 / 255.0,
            (value & 0xFF) as f32 / 255.0,
        );
    }
    NEUTRAL
}

fn color(value: (f32, f32, f32)) -> Color {
    Color::Rgb(Rgb::new(value.0, value.1, value.2, None))
}

fn text_width_mm(text: &str, size: f32, monospace: bool) -> f32 {
    let factor = if monospace { 0.6 } else { 0.52 };
    text.chars().count() as f32 * size * factor * 0.3528
}

fn text_ops(x: f32, y: f32, text: &str, size: f32, bold: bool, fill: (f32, f32, f32)) -> Vec<Op> {
    let font = if bold {
        BuiltinFont::HelveticaBold
    } else {
        BuiltinFont::Helvetica
    };

    vec![
        Op::StartTextSection,
        Op::SetTextCursor {
            pos: Point::new(Mm(x), Mm(y)),
        },
        Op::SetFont {
            font: PdfFontHandle::Builtin(font),
            size: Pt(size),
        },
        Op::SetFillColor { col: color(fill) },
        Op::ShowText {
            items: vec![TextItem::Text(text.to_string())],
        },
        Op::EndTextSection,
    ]
}

fn text_right_ops(
    right_x: f32,
    y: f32,
    text: &str,
    size: f32,
    bold: bool,
    fill: (f32, f32, f32),
) -> Vec<Op> {
    let width = text_width_mm(text, size, false);
    text_ops(right_x - width, y, text, size, bold, fill)
}

fn rect_ops(
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    fill: (f32, f32, f32),
    outline: (f32, f32, f32),
) -> Vec<Op> {
    vec![
        Op::SetFillColor { col: color(fill) },
        Op::SetOutlineColor {
            col: color(outline),
        },
        Op::SetOutlineThickness { pt: Pt(0.4) },
        Op::DrawRectangle {
            rectangle: Rect {
                mode: Some(PaintMode::FillStroke),
                ..Rect::from_xywh(
                    Pt(x * 2.834_645_7),
                    Pt(y * 2.834_645_7),
                    Pt(width * 2.834_645_7),
                    Pt(height * 2.834_645_7),
                )
            },
        },
    ]
}

fn line_ops(x1: f32, y1: f32, x2: f32, y2: f32, stroke: (f32, f32, f32)) -> Vec<Op> {
    vec![
        Op::SetOutlineColor { col: color(stroke) },
        Op::SetOutlineThickness { pt: Pt(0.5) },
        Op::DrawLine {
            line: printpdf::Line {
                points: vec![
                    LinePoint {
                        p: Point::new(Mm(x1), Mm(y1)),
                        bezier: false,
                    },
                    LinePoint {
                        p: Point::new(Mm(x2), Mm(y2)),
                        bezier: false,
                    },
                ],
                is_closed: false,
            },
        },
    ]
}

fn pie_ops(center_x: f32, center_y: f32, radius: f32, slices: &[Slice]) -> Vec<Op> {
    let total: f64 = slices.iter().map(|slice| slice.value).sum();
    if total <= 0.0 {
        return Vec::new();
    }

    let mut ops = Vec::new();
    let mut start = -std::f64::consts::FRAC_PI_2;
    let full_turn = std::f64::consts::TAU;

    for slice in slices {
        let sweep = slice.value / total * full_turn;
        if sweep <= 0.0 {
            continue;
        }
        let steps = ((sweep / (std::f64::consts::PI / 36.0)).ceil() as usize).max(2);
        let mut points = Vec::with_capacity(steps + 2);
        points.push(Point::new(Mm(center_x), Mm(center_y)));
        for step in 0..=steps {
            let angle = start + sweep * step as f64 / steps as f64;
            points.push(Point::new(
                Mm(center_x + radius * angle.cos() as f32),
                Mm(center_y + radius * angle.sin() as f32),
            ));
        }

        let ring = PolygonRing {
            points: points
                .into_iter()
                .map(|point| LinePoint {
                    p: point,
                    bezier: false,
                })
                .collect(),
        };

        ops.extend_from_slice(&[
            Op::SetFillColor {
                col: color(slice.color),
            },
            Op::SetOutlineColor { col: color(WHITE) },
            Op::SetOutlineThickness { pt: Pt(0.8) },
            Op::DrawPolygon {
                polygon: Polygon {
                    rings: vec![ring],
                    mode: PaintMode::FillStroke,
                    winding_order: WindingOrder::NonZero,
                },
            },
        ]);

        start += sweep;
    }

    ops
}

fn breakdown_slices(breakdown: &DimensionBreakdown) -> Vec<Slice> {
    group_slices(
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

fn group_slices(mut slices: Vec<Slice>) -> Vec<Slice> {
    slices.sort_by(|left, right| {
        right
            .value
            .partial_cmp(&left.value)
            .unwrap_or(Ordering::Equal)
            .then_with(|| left.label.cmp(&right.label))
    });

    if slices.len() > MAX_CHART_SLICES {
        let others: f64 = slices[MAX_CHART_SLICES - 1..]
            .iter()
            .map(|slice| slice.value)
            .sum();
        slices.truncate(MAX_CHART_SLICES - 1);
        slices.push(Slice {
            label: "Otras".to_string(),
            value: others,
            color: NEUTRAL,
        });
    }

    slices
}

fn format_integer(value: usize) -> String {
    group_digits(&value.to_string())
}

fn group_digits(value: &str) -> String {
    let mut grouped = String::with_capacity(value.len() + value.len() / 3);
    for (index, character) in value.chars().enumerate() {
        if index > 0 && (value.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(character);
    }
    grouped
}

fn format_decimal(value: f64) -> String {
    let negative = value < 0.0;
    let absolute = value.abs();
    let rendered = format!("{absolute:.2}");
    let (integer, decimals) = rendered.split_once('.').unwrap_or((&rendered, "00"));
    let grouped = group_digits(integer);
    if negative {
        format!("-{grouped}.{decimals}")
    } else {
        format!("{grouped}.{decimals}")
    }
}

fn format_percent(rate: f64) -> String {
    format!("{rate:.1}%")
}

fn percent_of(part: f64, total: f64) -> f64 {
    if total <= 0.0 {
        0.0
    } else {
        part / total * 100.0
    }
}

fn truncate_label(label: &str, max_chars: usize) -> String {
    if label.chars().count() <= max_chars {
        return label.to_string();
    }
    let mut truncated: String = label.chars().take(max_chars.saturating_sub(1)).collect();
    truncated.push('…');
    truncated
}

struct PdfReportBuilder<'a> {
    source_file_name: &'a str,
    report_title: &'a str,
    pages: Vec<Vec<Op>>,
    current: Vec<Op>,
    y: f32,
}

impl<'a> PdfReportBuilder<'a> {
    fn new(source_file_name: &'a str, report_title: &'a str) -> Self {
        Self {
            source_file_name,
            report_title,
            pages: Vec::new(),
            current: Vec::new(),
            y: PAGE_HEIGHT - MARGIN,
        }
    }

    fn add(&mut self, ops: impl IntoIterator<Item = Op>) {
        self.current.extend(ops);
    }

    fn text(&mut self, x: f32, y: f32, text: &str, size: f32, bold: bool, fill: (f32, f32, f32)) {
        self.add(text_ops(x, y, text, size, bold, fill));
    }

    fn text_right(
        &mut self,
        right_x: f32,
        y: f32,
        text: &str,
        size: f32,
        bold: bool,
        fill: (f32, f32, f32),
    ) {
        self.add(text_right_ops(right_x, y, text, size, bold, fill));
    }

    fn finish_page(&mut self) {
        if !self.current.is_empty() {
            self.pages.push(std::mem::take(&mut self.current));
        }
        self.y = PAGE_HEIGHT - MARGIN;
    }

    fn ensure_space(&mut self, height: f32) {
        if self.y - height < CONTENT_BOTTOM {
            self.finish_page();
        }
    }

    fn finish(mut self, _warnings: &mut Vec<String>) -> Vec<u8> {
        if !self.current.is_empty() {
            self.pages.push(std::mem::take(&mut self.current));
        }
        if self.pages.is_empty() {
            self.pages.push(Vec::new());
        }

        let total = self.pages.len();
        let source = self.source_file_name.to_string();
        let header_title = truncate_label(self.report_title, 40);
        for (index, ops) in self.pages.iter_mut().enumerate() {
            if index > 0 {
                ops.extend(text_ops(
                    MARGIN,
                    PAGE_HEIGHT - 14.0,
                    &format!("{header_title} · {source}"),
                    7.5,
                    false,
                    MUTED,
                ));
                ops.extend(line_ops(
                    MARGIN,
                    PAGE_HEIGHT - 17.0,
                    PAGE_WIDTH - MARGIN,
                    PAGE_HEIGHT - 17.0,
                    LINE,
                ));
            }

            ops.extend(line_ops(
                MARGIN,
                FOOTER_Y + 4.0,
                PAGE_WIDTH - MARGIN,
                FOOTER_Y + 4.0,
                LINE,
            ));
            ops.extend(text_ops(
                MARGIN,
                FOOTER_Y,
                &format!("Página {} de {total}", index + 1),
                7.5,
                false,
                MUTED,
            ));
            ops.extend(text_right_ops(
                PAGE_WIDTH - MARGIN,
                FOOTER_Y,
                "Generado localmente · Reportes CRM",
                7.5,
                false,
                MUTED,
            ));
        }

        let mut document = PdfDocument::new(self.report_title);
        let pages = self
            .pages
            .into_iter()
            .map(|ops| PdfPage::new(Mm(PAGE_WIDTH), Mm(PAGE_HEIGHT), ops))
            .collect();
        document.with_pages(pages);

        let mut pdf_warnings = Vec::new();
        document.save(&PdfSaveOptions::default(), &mut pdf_warnings)
    }

    fn write_cover(&mut self, data: &ReportData<'_>) {
        let date_columns = detect_date_columns(data.headers);
        let period = date_range(data.rows, &date_columns);
        let period_text = match period {
            Some((start, end)) => format!(
                "Periodo detectado: {} a {}",
                start.format("%d/%m/%Y"),
                end.format("%d/%m/%Y")
            ),
            None => "Periodo detectado: sin fechas reconocidas en el CSV".to_string(),
        };

        self.add(rect_ops(
            MARGIN,
            PAGE_HEIGHT - MARGIN - 1.0,
            22.0,
            1.2,
            SIGNAL,
            SIGNAL,
        ));
        let title_lines = cover_title_lines(self.report_title);
        let title_size = if title_lines.len() > 1 { 20.0 } else { 23.0 };
        self.text(MARGIN, 267.0, &title_lines[0], title_size, true, INK);
        let meta_top = if let Some(second) = title_lines.get(1) {
            self.text(MARGIN, 254.0, second, title_size, true, INK);
            245.0
        } else {
            257.0
        };
        self.text(
            MARGIN,
            meta_top,
            &format!("Archivo fuente: {}", data.source_file_name),
            8.5,
            false,
            MUTED,
        );
        self.text(
            MARGIN,
            meta_top - 6.0,
            &format!("Generado: {}", data.generated_at),
            8.5,
            false,
            MUTED,
        );
        self.text(MARGIN, meta_top - 12.0, &period_text, 8.5, false, MUTED);
        self.y = meta_top - 23.0;
    }

    fn write_kpi_band(&mut self, metrics: &ReportMetrics) {
        let gap = 4.0;
        let card_width = (CONTENT_WIDTH - 3.0 * gap) / 4.0;
        let card_height = 23.0;
        let top = self.y;
        let bottom = top - card_height;

        let estimated_sum = metrics.estimated_value.as_ref().and_then(|value| value.sum);
        let estimated_fallback = if metrics.estimated_value.is_none() {
            "Sin columna"
        } else if estimated_sum.is_none() {
            "Sin valor de cotización"
        } else {
            ""
        };

        let cards: [KpiCard<'_>; 4] = [
            (
                "Total de leads",
                Some(format_integer(metrics.total_records)),
                "",
                (0.945, 0.961, 0.976),
            ),
            (
                "Ventas realizadas",
                Some(format_integer(metrics.conversion_records)),
                "",
                (0.925, 0.992, 0.957),
            ),
            (
                "Tasa de venta",
                metrics.conversion_rate.map(format_percent),
                "Sin datos",
                (0.937, 0.965, 1.0),
            ),
            (
                "Valor de cotización total",
                estimated_sum.map(format_decimal),
                estimated_fallback,
                (1.0, 0.984, 0.922),
            ),
        ];

        for (index, (label, value, fallback, fill)) in cards.iter().enumerate() {
            let x = MARGIN + index as f32 * (card_width + gap);
            self.add(rect_ops(x, bottom, card_width, card_height, *fill, LINE));
            self.text(x + 4.0, top - 8.0, label, 7.5, true, MUTED);
            match value {
                Some(value) => {
                    self.text(x + 4.0, top - 18.5, value, 15.0, true, INK);
                }
                None => {
                    self.text(x + 4.0, top - 18.0, fallback, 8.5, false, MUTED);
                }
            }
        }

        self.y = bottom - 7.0;
    }

    fn write_privacy_note(&mut self) {
        let note = "Una venta realizada cuenta registros marcados como venta, no unidades vendidas. El valor de cotización proviene del CSV y no representa facturación. Este PDF solo incluye datos agregados: no contiene filas individuales ni datos de contacto.";
        self.write_wrapped(MARGIN, CONTENT_WIDTH, note, 7.5, MUTED, 3.8);
        self.y -= 3.0;
    }

    fn write_empty_state(&mut self) {
        self.ensure_space(20.0);
        self.text(
            MARGIN,
            self.y,
            "No hay registros incluidos con los filtros actuales.",
            11.0,
            true,
            INK,
        );
        self.y -= 8.0;
        self.write_wrapped(
            MARGIN,
            CONTENT_WIDTH,
            "No se dibujan gráficas vacías. Ajusta la limpieza o el archivo de origen y vuelve a exportar.",
            8.0,
            MUTED,
            4.0,
        );
        self.y -= 4.0;
    }

    fn section_title(&mut self, title: &str) -> f32 {
        self.ensure_space(16.0);
        let baseline = self.y - 8.0;
        self.text(MARGIN, baseline, title, 11.5, true, SIGNAL);
        self.add(line_ops(
            MARGIN,
            baseline - 2.0,
            PAGE_WIDTH - MARGIN,
            baseline - 2.0,
            LINE,
        ));
        self.y = baseline - 8.0;
        baseline
    }

    fn write_wrapped(
        &mut self,
        x: f32,
        width: f32,
        text: &str,
        size: f32,
        fill: (f32, f32, f32),
        leading: f32,
    ) {
        let max_chars = ((width / (size * 0.52 * 0.3528)).floor() as usize).max(10);
        for line in wrap_text(text, max_chars) {
            self.ensure_space(leading);
            self.text(x, self.y, &line, size, false, fill);
            self.y -= leading;
        }
    }

    fn write_pie_pair(
        &mut self,
        left_title: &str,
        left: &[Slice],
        right_title: &str,
        right: &[Slice],
    ) {
        if left.is_empty() && right.is_empty() {
            return;
        }

        let legend_rows = left.len().max(right.len());
        let group_height = (legend_rows as f32 * 4.6).max(38.0) + 12.0;
        self.ensure_space(group_height);
        let top = self.y;
        let half = (CONTENT_WIDTH - 8.0) / 2.0;

        self.write_pie_half(MARGIN, top, half, left_title, left);
        self.write_pie_half(MARGIN + half + 8.0, top, half, right_title, right);
        self.y = top - group_height;
    }

    fn write_pie_half(&mut self, x: f32, top: f32, width: f32, title: &str, slices: &[Slice]) {
        self.text(x, top - 4.0, title, 10.0, true, INK);
        if slices.is_empty() {
            self.text(x, top - 14.0, "Sin datos para graficar.", 8.0, false, MUTED);
            return;
        }

        let radius = 17.0;
        let center_x = x + radius + 1.0;
        let center_y = top - 10.0 - radius;
        self.add(pie_ops(center_x, center_y, radius, slices));

        let total: f64 = slices.iter().map(|slice| slice.value).sum();
        let mut legend_y = top - 11.0;
        let legend_x = x + radius * 2.0 + 5.0;
        for slice in slices {
            self.add(rect_ops(
                legend_x,
                legend_y - 1.0,
                2.6,
                2.6,
                slice.color,
                slice.color,
            ));
            let label = format!(
                "{} · {} · {}",
                truncate_label(&slice.label, 17),
                format_integer(slice.value.round() as usize),
                format_percent(percent_of(slice.value, total))
            );
            self.text(legend_x + 4.0, legend_y, &label, 7.2, false, INK);
            legend_y -= 4.6;
            if legend_y < top - 52.0 {
                break;
            }
        }

        let _ = width;
    }

    fn write_breakdown_table(
        &mut self,
        title: &str,
        breakdown: &DimensionBreakdown,
        missing_label: &str,
    ) {
        self.section_title(title);

        if breakdown.column.is_none() {
            self.write_wrapped(
                MARGIN,
                CONTENT_WIDTH,
                "No se detectó esta columna en el CSV; se omitió el desglose.",
                8.0,
                MUTED,
                4.0,
            );
            self.y -= 3.0;
            return;
        }

        let total = breakdown.total();
        let denominator = if total == 0 { 1.0 } else { total as f64 };
        let rows: Vec<Vec<String>> = breakdown
            .buckets
            .iter()
            .map(|bucket| {
                let label = if bucket.label.is_empty() {
                    missing_label.to_string()
                } else {
                    bucket.label.clone()
                };
                vec![
                    label,
                    format_integer(bucket.count),
                    format_percent(bucket.count as f64 / denominator * 100.0),
                ]
            })
            .collect();

        let total_row = vec![
            "Total".to_string(),
            format_integer(total),
            if total == 0 {
                "0.0%".to_string()
            } else {
                "100.0%".to_string()
            },
        ];

        self.write_table(
            &[
                ("Categoría", 94.0, false),
                ("Registros", 40.0, true),
                ("Porcentaje", 40.0, true),
            ],
            &rows,
            Some(&total_row),
        );
        self.y -= 4.0;
    }

    fn write_responsible_section(&mut self, metrics: &ReportMetrics, slices: &[Slice]) {
        self.section_title("Resumen por responsable");

        let details = metrics.responsible_details.as_deref().unwrap_or(&[]);
        let groups = metrics.records_by_responsible.as_deref().unwrap_or(&[]);

        if details.is_empty() && groups.is_empty() {
            let note = if metrics.records_by_responsible.is_none() {
                "No se detectó la columna de responsable; se omitió este cruce."
            } else {
                "No hay registros para este cruce con los filtros actuales."
            };
            self.write_wrapped(MARGIN, CONTENT_WIDTH, note, 8.0, MUTED, 4.0);
            self.y -= 3.0;
            return;
        }

        let (total_leads, total_conversions) = if details.is_empty() {
            (
                groups.iter().map(|group| group.total).sum::<usize>(),
                groups.iter().map(|group| group.conversions).sum::<usize>(),
            )
        } else {
            (
                details.iter().map(|detail| detail.total).sum::<usize>(),
                details
                    .iter()
                    .map(|detail| detail.conversions)
                    .sum::<usize>(),
            )
        };
        let has_estimated = metrics.estimated_value.is_some();

        let mut rows: Vec<Vec<String>> = Vec::new();
        if details.is_empty() {
            for group in groups {
                let mut row = vec![
                    group.label.clone(),
                    format_integer(group.total),
                    format_integer(group.conversions),
                    format_percent(percent_of(group.conversions as f64, group.total as f64)),
                    format_percent(percent_of(group.total as f64, total_leads as f64)),
                    format_percent(percent_of(
                        group.conversions as f64,
                        total_conversions as f64,
                    )),
                ];
                if has_estimated {
                    row.push("Sin datos".to_string());
                }
                rows.push(row);
            }
        } else {
            for detail in details {
                let mut row = vec![
                    detail.label.clone(),
                    format_integer(detail.total),
                    format_integer(detail.conversions),
                    format_percent(percent_of(detail.conversions as f64, detail.total as f64)),
                    format_percent(percent_of(detail.total as f64, total_leads as f64)),
                    format_percent(percent_of(
                        detail.conversions as f64,
                        total_conversions as f64,
                    )),
                ];
                if has_estimated {
                    row.push(
                        detail
                            .estimated_value
                            .as_ref()
                            .and_then(|estimated| estimated.sum)
                            .map(format_decimal)
                            .unwrap_or_else(|| "Sin datos".to_string()),
                    );
                }
                rows.push(row);
            }
        }

        let mut total_row = vec![
            "Total".to_string(),
            format_integer(total_leads),
            format_integer(total_conversions),
            format_percent(percent_of(total_conversions as f64, total_leads as f64)),
            format_percent(100.0),
            format_percent(100.0),
        ];
        if has_estimated {
            total_row.push(
                metrics
                    .estimated_value
                    .as_ref()
                    .and_then(|estimated| estimated.sum)
                    .map(format_decimal)
                    .unwrap_or_else(|| "Sin datos".to_string()),
            );
        }

        let columns: Vec<(&str, f32, bool)> = if has_estimated {
            vec![
                ("Responsable", 38.0, false),
                ("Leads", 14.0, true),
                ("Ventas realizadas", 24.0, true),
                ("Tasa de venta", 19.0, true),
                ("% leads", 15.0, true),
                ("% ventas", 16.0, true),
                ("Valor de cotización", 48.0, true),
            ]
        } else {
            vec![
                ("Responsable", 50.0, false),
                ("Leads", 22.0, true),
                ("Ventas realizadas", 26.0, true),
                ("Tasa de venta", 20.0, true),
                ("% leads", 26.0, true),
                ("% ventas", 30.0, true),
            ]
        };

        self.write_table(&columns, &rows, Some(&total_row));

        self.write_wrapped(
            MARGIN,
            CONTENT_WIDTH,
            "La tasa de venta usa los leads de cada responsable. Los porcentajes comparan cada responsable con el total de leads y de ventas realizadas del reporte.",
            7.5,
            MUTED,
            3.8,
        );

        if !slices.is_empty() {
            self.write_pie_full("Reparto de leads por responsable", slices);
        }
        self.y -= 4.0;
    }

    fn write_responsible_details(&mut self, metrics: &ReportMetrics) {
        self.section_title("Detalle por responsable");

        let Some(details) = metrics.responsible_details.as_deref() else {
            self.write_wrapped(
                MARGIN,
                CONTENT_WIDTH,
                "No se detectó la columna de responsable; se omitió el detalle por responsable.",
                8.0,
                MUTED,
                4.0,
            );
            self.y -= 3.0;
            return;
        };

        if details.is_empty() {
            self.write_wrapped(
                MARGIN,
                CONTENT_WIDTH,
                "No hay registros para el detalle por responsable con los filtros actuales.",
                8.0,
                MUTED,
                4.0,
            );
            self.y -= 3.0;
            return;
        }

        let total_leads: usize = details.iter().map(|detail| detail.total).sum();

        for detail in details {
            // Reserve room for the block header, the KPI line and the first
            // table header so a block never starts at the bottom of a page.
            self.ensure_space(40.0);
            let top = self.y;
            self.add(rect_ops(MARGIN, top - 8.0, CONTENT_WIDTH, 8.0, PAPER, LINE));
            self.text(MARGIN + 2.0, top - 5.4, &detail.label, 10.5, true, INK);
            self.y = top - 10.0;

            let kpi = format!(
                "Leads: {} · Ventas realizadas: {} · Tasa de venta: {} · Participación: {}",
                format_integer(detail.total),
                format_integer(detail.conversions),
                format_percent(percent_of(detail.conversions as f64, detail.total as f64,)),
                format_percent(percent_of(detail.total as f64, total_leads as f64))
            );
            self.write_wrapped(MARGIN, CONTENT_WIDTH, &kpi, 8.0, INK, 4.2);

            if let Some(estimated) = &detail.estimated_value {
                let estimated_text = format!(
                    "Valor de cotización: {} · Promedio: {} · Con valor: {} · Sin valor: {} · No reconocidos: {}",
                    estimated
                        .sum
                        .map(format_decimal)
                        .unwrap_or_else(|| "Sin datos".to_string()),
                    estimated
                        .average
                        .map(format_decimal)
                        .unwrap_or_else(|| "Sin datos".to_string()),
                    format_integer(estimated.valid_count),
                    format_integer(estimated.empty_count),
                    format_integer(estimated.invalid_count)
                );
                self.write_wrapped(MARGIN, CONTENT_WIDTH, &estimated_text, 8.0, INK, 4.2);
            }

            if detail.conversions == 0 {
                self.write_wrapped(
                    MARGIN,
                    CONTENT_WIDTH,
                    "Sin ventas realizadas registradas para este responsable; no se inventan valores.",
                    7.5,
                    MUTED,
                    3.8,
                );
            }

            self.write_detail_dimension_table("Estatus", &detail.status, detail.total);
            self.write_detail_dimension_table("Prioridad", &detail.priority, detail.total);
            self.write_detail_group_table("Producto", &detail.product);
            self.write_detail_group_table("Origen", &detail.source);
            self.write_detail_group_table("Medio", &detail.medium);
            self.write_detail_estimated_table(detail);

            self.y -= 4.0;
        }
    }

    fn detail_subtitle(&mut self, title: &str) {
        // Keep the subtitle attached to the table header and its first rows.
        self.ensure_space(30.0);
        self.text(MARGIN, self.y - 3.6, title, 9.5, true, SIGNAL);
        self.y -= 6.4;
    }

    fn write_detail_dimension_table(
        &mut self,
        title: &str,
        buckets: &[ResponsibleBucketCount],
        total: usize,
    ) {
        self.detail_subtitle(title);

        if buckets.is_empty() {
            self.write_wrapped(
                MARGIN,
                CONTENT_WIDTH,
                &format!(
                    "No se detectó la columna de {} en el CSV; se omitió este desglose.",
                    title.to_lowercase()
                ),
                7.5,
                MUTED,
                3.8,
            );
            return;
        }

        let rows: Vec<Vec<String>> = buckets
            .iter()
            .filter(|bucket| bucket.total > 0)
            .map(|bucket| {
                vec![
                    bucket.label.clone(),
                    format_integer(bucket.total),
                    format_percent(percent_of(bucket.total as f64, total as f64)),
                ]
            })
            .collect();

        if rows.is_empty() {
            self.write_wrapped(
                MARGIN,
                CONTENT_WIDTH,
                "Sin registros en este desglose para el responsable.",
                7.5,
                MUTED,
                3.8,
            );
            return;
        }

        let total_row = vec![
            "Total".to_string(),
            format_integer(total),
            format_percent(100.0),
        ];
        self.write_table(
            &[
                ("Categoría", 90.0, false),
                ("Registros", 42.0, true),
                ("Porcentaje", 42.0, true),
            ],
            &rows,
            Some(&total_row),
        );
        self.y -= 2.0;
    }

    fn write_detail_group_table(&mut self, title: &str, buckets: &[ResponsibleBucketCount]) {
        self.detail_subtitle(title);

        if buckets.is_empty() {
            self.write_wrapped(
                MARGIN,
                CONTENT_WIDTH,
                &format!(
                    "No se detectó la columna de {} en el CSV; se omitió este desglose.",
                    title.to_lowercase()
                ),
                7.5,
                MUTED,
                3.8,
            );
            return;
        }

        let rows: Vec<Vec<String>> = buckets
            .iter()
            .filter(|bucket| bucket.total > 0 || bucket.conversions > 0)
            .map(|bucket| {
                vec![
                    bucket.label.clone(),
                    format_integer(bucket.total),
                    format_integer(bucket.conversions),
                ]
            })
            .collect();

        if rows.is_empty() {
            self.write_wrapped(
                MARGIN,
                CONTENT_WIDTH,
                "Sin registros en este desglose para el responsable.",
                7.5,
                MUTED,
                3.8,
            );
            return;
        }

        let total_leads: usize = buckets.iter().map(|bucket| bucket.total).sum();
        let total_conversions: usize = buckets.iter().map(|bucket| bucket.conversions).sum();
        let total_row = vec![
            "Total".to_string(),
            format_integer(total_leads),
            format_integer(total_conversions),
        ];
        self.write_table(
            &[
                (title, 94.0, false),
                ("Leads", 40.0, true),
                ("Ventas realizadas", 40.0, true),
            ],
            &rows,
            Some(&total_row),
        );
        self.y -= 2.0;
    }

    fn write_detail_estimated_table(&mut self, detail: &ResponsibleDetail) {
        self.detail_subtitle("Valor de cotización");

        let Some(estimated) = &detail.estimated_value else {
            self.write_wrapped(
                MARGIN,
                CONTENT_WIDTH,
                "No se detectó una columna de valor de cotización; se omitió este desglose.",
                7.5,
                MUTED,
                3.8,
            );
            return;
        };

        if detail.estimated_by_status.is_empty() {
            self.write_wrapped(
                MARGIN,
                CONTENT_WIDTH,
                &format!(
                    "Sin desglose por estatus. Suma: {} · Con valor: {} · Sin valor: {} · No reconocidos: {}.",
                    estimated
                        .sum
                        .map(format_decimal)
                        .unwrap_or_else(|| "Sin datos".to_string()),
                    format_integer(estimated.valid_count),
                    format_integer(estimated.empty_count),
                    format_integer(estimated.invalid_count)
                ),
                7.5,
                MUTED,
                3.8,
            );
            return;
        }

        let rows: Vec<Vec<String>> = detail
            .estimated_by_status
            .iter()
            .map(|group| {
                vec![
                    group.label.clone(),
                    format_decimal(group.sum.unwrap_or(0.0)),
                    format_integer(group.valid_count),
                    format_integer(group.empty_count),
                    format_integer(group.invalid_count),
                ]
            })
            .collect();
        let total_row = vec![
            "Total".to_string(),
            format_decimal(
                detail
                    .estimated_by_status
                    .iter()
                    .filter_map(|group| group.sum)
                    .sum(),
            ),
            format_integer(
                detail
                    .estimated_by_status
                    .iter()
                    .map(|group| group.valid_count)
                    .sum(),
            ),
            format_integer(
                detail
                    .estimated_by_status
                    .iter()
                    .map(|group| group.empty_count)
                    .sum(),
            ),
            format_integer(
                detail
                    .estimated_by_status
                    .iter()
                    .map(|group| group.invalid_count)
                    .sum(),
            ),
        ];

        self.write_table(
            &[
                ("Estatus", 64.0, false),
                ("Suma", 40.0, true),
                ("Con valor", 24.0, true),
                ("Sin valor", 23.0, true),
                ("No reconocido", 23.0, true),
            ],
            &rows,
            Some(&total_row),
        );
        self.y -= 2.0;
    }

    fn write_reading_guide(&mut self, metrics: &ReportMetrics) {
        self.section_title("Glosario de indicadores");
        self.write_wrapped(
            MARGIN,
            CONTENT_WIDTH,
            "Estas definiciones aplican a todos los indicadores del reporte. Los conteos se basan en los registros incluidos después de la limpieza.",
            7.5,
            MUTED,
            3.8,
        );
        self.y -= 2.0;

        for entry in build_report_guide(metrics, ReportGuideFormat::Pdf) {
            // Keep the concept together with at least the first lines of its
            // explanation instead of leaving an orphan heading at page bottom.
            self.ensure_space(20.0);
            self.text(MARGIN, self.y - 3.2, entry.concept, 8.5, true, INK);
            self.y -= 5.4;
            self.write_wrapped(MARGIN, CONTENT_WIDTH, &entry.meaning, 7.5, INK, 3.8);
            self.write_wrapped(
                MARGIN,
                CONTENT_WIDTH,
                &format!("Cálculo: {}", entry.calculation),
                7.5,
                MUTED,
                3.8,
            );
            self.y -= 1.8;
        }

        self.y -= 2.0;
    }

    fn write_pie_full(&mut self, title: &str, slices: &[Slice]) {
        let legend_rows = slices.len();
        let height = (legend_rows as f32 * 4.8).max(44.0) + 8.0;
        self.ensure_space(height);
        let top = self.y;
        self.text(MARGIN, top - 4.0, title, 10.0, true, INK);

        let radius = 19.0;
        let center_x = MARGIN + radius + 1.0;
        let center_y = top - 8.0 - radius;
        self.add(pie_ops(center_x, center_y, radius, slices));

        let total: f64 = slices.iter().map(|slice| slice.value).sum();
        let legend_x = MARGIN + radius * 2.0 + 10.0;
        let mut legend_y = top - 12.0;
        for slice in slices {
            self.add(rect_ops(
                legend_x,
                legend_y - 1.0,
                3.0,
                3.0,
                slice.color,
                slice.color,
            ));
            let label = format!(
                "{} · {} leads · {}",
                truncate_label(&slice.label, 30),
                format_integer(slice.value.round() as usize),
                format_percent(percent_of(slice.value, total))
            );
            self.text(legend_x + 5.0, legend_y, &label, 8.0, false, INK);
            legend_y -= 4.8;
        }

        self.y = top - height;
    }

    fn write_estimated_value_section(&mut self, metrics: &ReportMetrics) {
        self.section_title("Valor de cotización");

        let Some(estimated) = &metrics.estimated_value else {
            self.write_wrapped(
                MARGIN,
                CONTENT_WIDTH,
                "No se detectó una columna de valor de cotización; se omitió este análisis.",
                8.0,
                MUTED,
                4.0,
            );
            self.y -= 3.0;
            return;
        };

        self.write_wrapped(
            MARGIN,
            CONTENT_WIDTH,
            &format!("Columna analizada: «{}».", estimated.column),
            8.0,
            INK,
            4.2,
        );

        let summary = format!(
            "Suma de valores de los leads: {} · Promedio por lead: {} · Con valor: {} · Sin valor: {} · No reconocidos: {}",
            estimated
                .sum
                .map(format_decimal)
                .unwrap_or_else(|| "Sin datos".to_string()),
            estimated
                .average
                .map(format_decimal)
                .unwrap_or_else(|| "Sin datos".to_string()),
            format_integer(estimated.valid_count),
            format_integer(estimated.empty_count),
            format_integer(estimated.invalid_count)
        );
        self.write_wrapped(MARGIN, CONTENT_WIDTH, &summary, 8.0, INK, 4.2);
        self.y -= 2.0;

        self.ensure_space(12.0);
        self.text(
            MARGIN,
            self.y - 2.0,
            "Cómo interpretar los valores",
            9.0,
            true,
            INK,
        );
        self.y -= 6.2;
        for note in [VALID_VALUE_NOTE, EMPTY_VALUE_NOTE, INVALID_VALUE_NOTE] {
            self.write_wrapped(MARGIN, CONTENT_WIDTH, note, 7.5, MUTED, 3.8);
        }
        if !estimated.invalid_samples.is_empty() {
            self.write_wrapped(
                MARGIN,
                CONTENT_WIDTH,
                &format!(
                    "Ejemplos de valores no reconocidos detectados en el archivo: {}.",
                    quoted_samples(&estimated.invalid_samples)
                ),
                7.5,
                WARNING,
                3.8,
            );
        }
        self.y -= 3.0;

        let Some(by_status) = metrics.estimated_value_by_status.as_deref() else {
            self.write_wrapped(
                MARGIN,
                CONTENT_WIDTH,
                "No se detectó la columna de estatus; se omitió el desglose del valor de cotización por estatus.",
                8.0,
                MUTED,
                4.0,
            );
            self.y -= 3.0;
            return;
        };

        if by_status.is_empty() {
            self.write_wrapped(
                MARGIN,
                CONTENT_WIDTH,
                "No hay registros con estatus para desglosar el valor de cotización.",
                8.0,
                MUTED,
                4.0,
            );
            self.y -= 3.0;
            return;
        }

        let mut slices: Vec<Slice> = by_status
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
        });

        if !slices.is_empty() {
            self.write_bar_chart("Valor de cotización por estatus", &slices);
        } else {
            self.write_wrapped(
                MARGIN,
                CONTENT_WIDTH,
                "No hay valores de cotización por estatus; no se dibujó la gráfica.",
                8.0,
                MUTED,
                4.0,
            );
            self.y -= 3.0;
        }

        let rows: Vec<Vec<String>> = by_status
            .iter()
            .map(|group| {
                vec![
                    group.label.clone(),
                    format_decimal(group.sum.unwrap_or(0.0)),
                    format_integer(group.valid_count),
                    format_integer(group.empty_count),
                    format_integer(group.invalid_count),
                ]
            })
            .collect();
        let total_sum: f64 = by_status.iter().filter_map(|group| group.sum).sum();
        let total_row = vec![
            "Total".to_string(),
            format_decimal(total_sum),
            format_integer(
                by_status
                    .iter()
                    .map(|group| group.valid_count)
                    .sum::<usize>(),
            ),
            format_integer(
                by_status
                    .iter()
                    .map(|group| group.empty_count)
                    .sum::<usize>(),
            ),
            format_integer(
                by_status
                    .iter()
                    .map(|group| group.invalid_count)
                    .sum::<usize>(),
            ),
        ];

        self.write_table(
            &[
                ("Estatus", 64.0, false),
                ("Suma", 40.0, true),
                ("Con valor", 24.0, true),
                ("Sin valor", 23.0, true),
                ("No reconocido", 23.0, true),
            ],
            &rows,
            Some(&total_row),
        );

        self.write_wrapped(
            MARGIN,
            CONTENT_WIDTH,
            "Si un estatus no tiene valores reconocidos se muestra 0.00 en la suma. La suma y el promedio usan solo valores reconocidos del CSV.",
            7.5,
            MUTED,
            3.8,
        );
        self.y -= 4.0;

        self.write_estimated_value_by_product_section(metrics);
    }

    fn write_estimated_value_by_product_section(&mut self, metrics: &ReportMetrics) {
        let Some(by_product) = metrics.estimated_value_by_product.as_deref() else {
            self.write_wrapped(
                MARGIN,
                CONTENT_WIDTH,
                "No se detectó una columna de producto; se omitió el valor de cotización por producto.",
                8.0,
                MUTED,
                4.0,
            );
            self.y -= 3.0;
            return;
        };

        if by_product.is_empty() {
            self.write_wrapped(
                MARGIN,
                CONTENT_WIDTH,
                "No hay registros con producto para desglosar el valor de cotización.",
                8.0,
                MUTED,
                4.0,
            );
            self.y -= 3.0;
            return;
        }

        self.section_title("Valor de cotización por producto");

        let slices = group_slices(
            by_product
                .iter()
                .filter_map(|group| {
                    group.sum.map(|sum| Slice {
                        label: group.label.clone(),
                        value: sum,
                        color: parse_hex_color(&group.color_hex),
                    })
                })
                .collect(),
        );

        if !slices.is_empty() {
            self.write_bar_chart("Valor de cotización por producto", &slices);
        } else {
            self.write_wrapped(
                MARGIN,
                CONTENT_WIDTH,
                "No hay valores de cotización por producto; no se dibujó la gráfica.",
                8.0,
                MUTED,
                4.0,
            );
            self.y -= 3.0;
        }

        let rows: Vec<Vec<String>> = by_product
            .iter()
            .map(|group| {
                vec![
                    group.label.clone(),
                    format_decimal(group.sum.unwrap_or(0.0)),
                    format_integer(group.valid_count),
                    format_integer(group.empty_count),
                    format_integer(group.invalid_count),
                ]
            })
            .collect();
        let total_row = vec![
            "Total".to_string(),
            format_decimal(by_product.iter().filter_map(|group| group.sum).sum()),
            format_integer(
                by_product
                    .iter()
                    .map(|group| group.valid_count)
                    .sum::<usize>(),
            ),
            format_integer(
                by_product
                    .iter()
                    .map(|group| group.empty_count)
                    .sum::<usize>(),
            ),
            format_integer(
                by_product
                    .iter()
                    .map(|group| group.invalid_count)
                    .sum::<usize>(),
            ),
        ];

        self.write_table(
            &[
                ("Producto", 64.0, false),
                ("Suma", 40.0, true),
                ("Con valor", 24.0, true),
                ("Sin valor", 23.0, true),
                ("No reconocido", 23.0, true),
            ],
            &rows,
            Some(&total_row),
        );

        self.write_wrapped(
            MARGIN,
            CONTENT_WIDTH,
            "Los leads sin producto se agrupan en «Sin producto». La suma de los productos coincide con el total del reporte.",
            7.5,
            MUTED,
            3.8,
        );
        self.y -= 4.0;
    }

    fn write_bar_chart(&mut self, title: &str, slices: &[Slice]) {
        let row_height = 7.2;
        let header_height = 9.0;
        let chart_height = header_height + slices.len() as f32 * row_height + 2.0;
        self.ensure_space(chart_height);
        let top = self.y;

        self.text(MARGIN, top - 4.0, title, 10.0, true, INK);

        let label_width = 58.0;
        let value_width = 34.0;
        let bar_width = CONTENT_WIDTH - label_width - value_width;
        let max = slices
            .iter()
            .map(|slice| slice.value)
            .fold(0.0_f64, f64::max);
        let min = slices
            .iter()
            .map(|slice| slice.value)
            .fold(0.0_f64, f64::min);
        let span = (max - min).max(1.0);
        let zero_x = MARGIN + label_width + ((-min) / span) as f32 * bar_width;

        let mut y = top - header_height;
        for slice in slices {
            let label = truncate_label(&slice.label, 24);
            self.text(MARGIN, y, &label, 8.0, false, INK);

            let value_x = zero_x + (slice.value / span) as f32 * bar_width;
            let start = zero_x.min(value_x);
            let width = (value_x - zero_x).abs().max(0.4);
            self.add(rect_ops(
                start,
                y - 1.8,
                width,
                4.2,
                slice.color,
                slice.color,
            ));
            self.text(
                MARGIN + label_width + bar_width + 2.0,
                y,
                &format_decimal(slice.value),
                7.5,
                false,
                MUTED,
            );
            y -= row_height;
        }

        self.y = top - chart_height;
    }

    fn write_table(
        &mut self,
        columns: &[(&str, f32, bool)],
        rows: &[Vec<String>],
        total_row: Option<&[String]>,
    ) {
        let row_height = 6.4;
        let header_height = 6.6;
        self.ensure_space(header_height + row_height * 2.0);

        let header = |builder: &mut Self| {
            let top = builder.y;
            builder.add(rect_ops(
                MARGIN,
                top - header_height,
                CONTENT_WIDTH,
                header_height,
                PAPER,
                LINE,
            ));
            let mut x = MARGIN + 2.0;
            for (label, width, right) in columns {
                if *right {
                    builder.text_right(x + width - 2.0, top - 4.4, label, 7.5, true, MUTED);
                } else {
                    builder.text(x, top - 4.4, label, 7.5, true, MUTED);
                }
                x += width;
            }
            builder.y = top - header_height;
        };

        header(self);

        for row in rows {
            if self.y - row_height < CONTENT_BOTTOM {
                self.finish_page();
                header(self);
            }
            self.write_table_row(columns, row, row_height, false);
        }

        if let Some(total) = total_row {
            if self.y - row_height < CONTENT_BOTTOM {
                self.finish_page();
                header(self);
            }
            self.write_table_row(columns, total, row_height, true);
        }
    }

    fn write_table_row(
        &mut self,
        columns: &[(&str, f32, bool)],
        row: &[String],
        height: f32,
        bold: bool,
    ) {
        let top = self.y;
        if bold {
            self.add(rect_ops(
                MARGIN,
                top - height,
                CONTENT_WIDTH,
                height,
                PAPER,
                LINE,
            ));
        }
        let mut x = MARGIN + 2.0;
        for (index, (_, width, right)) in columns.iter().enumerate() {
            let value = row.get(index).map(String::as_str).unwrap_or("");
            if *right {
                self.text_right(x + width - 2.0, top - 4.3, value, 8.0, bold, INK);
            } else {
                self.text(x, top - 4.3, value, 8.0, bold, INK);
            }
            x += width;
        }
        self.add(line_ops(
            MARGIN,
            top - height,
            PAGE_WIDTH - MARGIN,
            top - height,
            LINE,
        ));
        self.y = top - height;
    }

    fn write_warnings(&mut self, data: &ReportData<'_>) {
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

        self.section_title("Advertencias y notas");
        if warnings.is_empty() {
            self.write_wrapped(
                MARGIN,
                CONTENT_WIDTH,
                "Sin advertencias: los desgloses reconcilian con el total incluido.",
                8.0,
                MUTED,
                4.0,
            );
        } else {
            for warning in warnings {
                self.write_wrapped(
                    MARGIN,
                    CONTENT_WIDTH,
                    &format!("· {warning}"),
                    8.0,
                    WARNING,
                    4.0,
                );
            }
        }
        self.y -= 4.0;
    }

    fn write_closing_note(&mut self) {
        self.write_wrapped(
            MARGIN,
            CONTENT_WIDTH,
            &format!(
                "Los colores provienen de las categorías activas en Configuración. «Sin dato» y «Sin catalogar» usan colores neutros. Reporte generado localmente desde {}.",
                self.source_file_name
            ),
            7.5,
            MUTED,
            3.8,
        );
    }
}

fn cover_title_lines(title: &str) -> Vec<String> {
    let lines = wrap_text(title, 40);
    if lines.len() <= 2 {
        return lines
            .into_iter()
            .map(|line| truncate_label(&line, 40))
            .collect();
    }

    let mut second = lines[1].clone();
    for word in lines[2..].join(" ").split_whitespace() {
        if second.chars().count() + 1 + word.chars().count() <= 39 {
            second.push(' ');
            second.push_str(word);
        } else {
            break;
        }
    }
    if second.chars().count() < 39 {
        second.push('…');
    }

    vec![lines[0].clone(), second]
}

fn wrap_text(text: &str, max_chars: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();

    for word in text.split_whitespace() {
        if current.is_empty() {
            current.push_str(word);
        } else if current.chars().count() + 1 + word.chars().count() <= max_chars {
            current.push(' ');
            current.push_str(word);
        } else {
            lines.push(std::mem::take(&mut current));
            current.push_str(word);
        }
    }

    if !current.is_empty() {
        lines.push(current);
    }

    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_decimal_groups_thousands_and_keeps_two_decimals() {
        assert_eq!(format_decimal(1234.5), "1,234.50");
        assert_eq!(format_decimal(-9876.0), "-9,876.00");
        assert_eq!(format_decimal(0.0), "0.00");
    }

    #[test]
    fn format_integer_groups_thousands() {
        assert_eq!(format_integer(0), "0");
        assert_eq!(format_integer(999), "999");
        assert_eq!(format_integer(1234567), "1,234,567");
    }

    #[test]
    fn wrap_text_respects_the_character_budget() {
        let lines = wrap_text("una dos tres cuatro cinco", 10);
        assert_eq!(lines, vec!["una dos", "tres", "cuatro", "cinco"]);
        assert!(lines.iter().all(|line| line.chars().count() <= 10));
    }

    #[test]
    fn group_slices_keeps_tables_but_groups_smallest_for_chart() {
        let slices: Vec<Slice> = (1..=12)
            .map(|index| Slice {
                label: format!("Grupo {index:02}"),
                value: index as f64,
                color: NEUTRAL,
            })
            .collect();
        let grouped = group_slices(slices);
        assert_eq!(grouped.len(), 10);
        assert_eq!(grouped[9].label, "Otras");
        assert_eq!(grouped[9].value, 6.0);
    }
}
