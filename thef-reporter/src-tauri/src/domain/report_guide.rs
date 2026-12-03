use crate::domain::metrics::ReportMetrics;
use crate::domain::report::{MISSING_LABEL, MISSING_STATUS_LABEL, UNCATALOGUED_LABEL};

/// Short definitions reused next to the value tables so the reader does not
/// have to jump to the glossary to understand a count.
pub const VALID_VALUE_NOTE: &str =
    "Valor de cotización reconocido: número interpretable que se incluye en la suma y el promedio.";
pub const EMPTY_VALUE_NOTE: &str = "Lead sin valor de cotización: celda sin contenido que se cuenta aparte y no se interpreta como cero.";
pub const INVALID_VALUE_NOTE: &str = "Valor no reconocido: contenido que no se pudo interpretar como número y se excluye de la suma y del promedio.";

/// One row of the reading guide included in XLSX and PDF reports.
///
/// `meaning` explains the concept in plain Spanish and `calculation` states
/// what is counted, excluded or kept apart. Keeping both fields separate makes
/// the same guide reusable without duplicating the wording in each writer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportGuideEntry {
    pub concept: &'static str,
    pub meaning: String,
    pub calculation: String,
}

/// Output in which the guide is shown. The responsible filter only exists in
/// the spreadsheet, so its entry is omitted from the PDF glossary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportGuideFormat {
    Spreadsheet,
    Pdf,
}

/// Builds the guide with only the concepts that apply to the current report.
///
/// Value rows are omitted when the CSV has no estimated-value column, and the
/// responsible filter row only appears for the spreadsheet when a responsible
/// breakdown exists.
pub fn build_report_guide(
    metrics: &ReportMetrics,
    format: ReportGuideFormat,
) -> Vec<ReportGuideEntry> {
    let mut entries = vec![
        ReportGuideEntry {
            concept: "Registros incluidos",
            meaning:
                "Filas del CSV que permanecen después de aplicar la limpieza y los filtros de esta sesión."
                    .to_string(),
            calculation:
                "Es la base de todos los conteos y porcentajes; los totales del reporte deben coincidir con esta cifra."
                    .to_string(),
        },
        ReportGuideEntry {
            concept: "Ventas realizadas",
            meaning:
                "Registros cuyo estatus está marcado como venta en Configuración; por defecto, «compra»."
                    .to_string(),
            calculation:
                "Cuenta registros, no unidades vendidas ni pedidos confirmados. No confirma facturación."
                    .to_string(),
        },
        ReportGuideEntry {
            concept: "Lead / registro",
            meaning:
                "Cada fila incluida del CSV se cuenta como un lead o registro comercial."
                    .to_string(),
            calculation:
                "No se afirma que sean clientes únicos ni se infieren unidades vendidas; la limpieza puede eliminar duplicados si el usuario lo configura."
                    .to_string(),
        },
        ReportGuideEntry {
            concept: "Tasa de venta",
            meaning:
                "Porcentaje de los leads incluidos que terminó en venta."
                    .to_string(),
            calculation:
                "Ventas realizadas ÷ registros incluidos × 100. Si no hay registros, se muestra «Sin datos». No representa unidades vendidas ni confirma facturación."
                    .to_string(),
        },
        ReportGuideEntry {
            concept: "Participación / % del total",
            meaning:
                "Porcentaje que representa un grupo (responsable, producto, origen o medio) sobre el total incluido."
                    .to_string(),
            calculation:
                "Registros del grupo ÷ registros incluidos × 100. Se calcula con registros, no con importes."
                    .to_string(),
        },
        ReportGuideEntry {
            concept: MISSING_LABEL,
            meaning:
                "El campo de la dimensión está vacío o no tiene un valor aplicable en el CSV."
                    .to_string(),
            calculation:
                "Se muestra con color neutro y se cuenta aparte. No se convierte en una categoría comercial inventada."
                    .to_string(),
        },
        ReportGuideEntry {
            concept: MISSING_STATUS_LABEL,
            meaning: "El registro no tiene estatus informado.".to_string(),
            calculation:
                "Se cuenta aparte de los estatus configurados; no equivale a «nuevo» ni a «compra»."
                    .to_string(),
        },
        ReportGuideEntry {
            concept: UNCATALOGUED_LABEL,
            meaning:
                "El CSV contiene un valor que no coincide con ninguna categoría activa de Configuración."
                    .to_string(),
            calculation:
                "Se conserva para no perder registros. Revisa la categoría en Configuración o el valor del CSV si no debería aparecer."
                    .to_string(),
        },
        ReportGuideEntry {
            concept: "Categorías configurables",
            meaning:
                "Estatus, prioridad, origen y medio usan las etiquetas, colores y equivalencias activas en Configuración."
                    .to_string(),
            calculation:
                "Si una categoría se elimina o el CRM envía un valor nuevo, el registro se conserva y se marca como «Sin catalogar»."
                    .to_string(),
        },
        ReportGuideEntry {
            concept: "Periodo detectado",
            meaning: "Rango de fechas reconocidas en las columnas de fecha del CSV.".to_string(),
            calculation:
                "Es informativo y no filtra registros por sí mismo; para filtrar por fecha usa la limpieza."
                    .to_string(),
        },
    ];

    if let Some(estimated) = &metrics.estimated_value {
        entries.push(ReportGuideEntry {
            concept: "Valor de cotización",
            meaning: format!(
                "Columna «{}» interpretada como importe o valor numérico de referencia de cada lead.",
                estimated.column
            ),
            calculation:
                "Solo se suman los valores reconocidos. No representa facturación real ni un importe confirmado."
                    .to_string(),
        });
        entries.push(ReportGuideEntry {
            concept: "Valor de cotización reconocido",
            meaning:
                "La celda contiene un número interpretable. Se admiten signo, separadores de miles, decimales y símbolos de moneda comunes."
                    .to_string(),
            calculation:
                "Se incluye en la suma y el promedio del valor de cotización; el conteo aparece en «Con valor de cotización»."
                    .to_string(),
        });
        entries.push(ReportGuideEntry {
            concept: "Lead sin valor de cotización",
            meaning: "La celda no tiene contenido después de quitar espacios.".to_string(),
            calculation:
                "Se cuenta aparte y nunca se trata como cero; no afecta la suma ni el promedio."
                    .to_string(),
        });
        entries.push(ReportGuideEntry {
            concept: "Valor no reconocido",
            meaning:
                "La celda contiene texto, una fecha u otro contenido que no puede interpretarse como número."
                    .to_string(),
            calculation:
                "Se excluye de la suma y del promedio; los ejemplos se muestran en «Advertencias y notas»."
                    .to_string(),
        });

        if metrics
            .estimated_value_by_status
            .as_ref()
            .is_some_and(|groups| !groups.is_empty())
        {
            entries.push(ReportGuideEntry {
                concept: "Valor de cotización por estatus",
                meaning:
                    "Desglose de la suma y de los valores reconocidos, sin valor y no reconocidos para cada estatus."
                        .to_string(),
                calculation:
                    "Ayuda a ubicar qué etapa concentra el valor y qué celdas requieren corrección."
                        .to_string(),
            });
        }

        if metrics
            .estimated_value_by_product
            .as_ref()
            .is_some_and(|groups| !groups.is_empty())
        {
            entries.push(ReportGuideEntry {
                concept: "Valor de cotización por producto",
                meaning:
                    "Suma de los valores de cotización de todos los leads incluidos, agrupados por producto."
                        .to_string(),
                calculation:
                    "Incluye los leads con y sin venta, y el grupo «Sin producto». Reconciliación: la suma de los productos coincide con el total del reporte."
                        .to_string(),
            });
        }
    }

    if format == ReportGuideFormat::Spreadsheet
        && metrics
            .responsible_details
            .as_ref()
            .is_some_and(|details| !details.is_empty())
    {
        entries.push(ReportGuideEntry {
            concept: "Filtro por responsable",
            meaning:
                "Lista desplegable de la hoja Resumen para ver todos los responsables o solo uno."
                    .to_string(),
            calculation:
                "Recalcula tablas y gráficas de Resumen y Análisis comercial. No modifica la hoja Datos RAW ni el PDF."
                    .to_string(),
        });
    }

    entries.push(ReportGuideEntry {
        concept: "Gráficas",
        meaning: "Cada categoría conserva su color, orden y posición.".to_string(),
        calculation: match format {
            ReportGuideFormat::Spreadsheet => {
                "Sin macros, las categorías sin registros para el responsable elegido se muestran en cero, pero no desaparecen."
                    .to_string()
            }
            ReportGuideFormat::Pdf => {
                "Las categorías sin registros se muestran en cero; no se ocultan, para conservar la comparación."
                    .to_string()
            }
        },
    });

    entries
}

/// Quotes invalid samples for use in warning rows and notes.
pub fn quoted_samples(samples: &[String]) -> String {
    samples
        .iter()
        .map(|sample| format!("«{sample}»"))
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::metrics::MetricsEngine;

    fn analyze(headers: &[&str], rows: &[&[&str]]) -> ReportMetrics {
        let headers: Vec<String> = headers.iter().map(|header| header.to_string()).collect();
        let rows: Vec<Vec<String>> = rows
            .iter()
            .map(|row| row.iter().map(|value| value.to_string()).collect())
            .collect();
        MetricsEngine::analyze(&headers, &rows, &[]).expect("metrics")
    }

    fn concepts(metrics: &ReportMetrics, format: ReportGuideFormat) -> Vec<String> {
        build_report_guide(metrics, format)
            .into_iter()
            .map(|entry| entry.concept.to_string())
            .collect()
    }

    #[test]
    fn guide_explains_valid_empty_and_invalid_values_with_column_name() {
        let metrics = analyze(
            &["responsable", "valor_estimado"],
            &[&["Ana", "100"], &["Luis", "pendiente"]],
        );

        let guide = build_report_guide(&metrics, ReportGuideFormat::Spreadsheet);
        let estimated = guide
            .iter()
            .find(|entry| entry.concept == "Valor de cotización")
            .expect("estimated row");
        assert!(estimated.meaning.contains("valor_estimado"));

        for concept in [
            "Valor de cotización reconocido",
            "Lead sin valor de cotización",
            "Valor no reconocido",
        ] {
            assert!(
                guide.iter().any(|entry| entry.concept == concept),
                "missing guide row: {concept}"
            );
        }
    }

    #[test]
    fn guide_explains_product_values_when_the_column_exists() {
        let metrics = analyze(
            &["producto", "valor_estimado"],
            &[&["Curso A", "100"], &["Curso B", "250"]],
        );

        let guide = build_report_guide(&metrics, ReportGuideFormat::Spreadsheet);
        assert!(
            guide
                .iter()
                .any(|entry| entry.concept == "Valor de cotización por producto")
        );
    }

    #[test]
    fn guide_omits_value_rows_when_the_column_is_missing() {
        let metrics = analyze(&["responsable"], &[&["Ana"]]);
        let concepts = concepts(&metrics, ReportGuideFormat::Spreadsheet);

        assert!(
            !concepts
                .iter()
                .any(|concept| concept == "Valor de cotización reconocido")
        );
        assert!(
            !concepts
                .iter()
                .any(|concept| concept == "Lead sin valor de cotización")
        );
        assert!(
            !concepts
                .iter()
                .any(|concept| concept == "Valor no reconocido")
        );
        assert!(
            concepts
                .iter()
                .any(|concept| concept == "Filtro por responsable")
        );
    }

    #[test]
    fn guide_mentions_the_responsible_filter_only_when_details_exist() {
        let with_responsible = analyze(&["responsable"], &[&["Ana"]]);
        let without_responsible = analyze(&["nombre"], &[&["Ana"]]);

        assert!(
            concepts(&with_responsible, ReportGuideFormat::Spreadsheet)
                .iter()
                .any(|concept| concept == "Filtro por responsable")
        );
        assert!(
            !concepts(&with_responsible, ReportGuideFormat::Pdf)
                .iter()
                .any(|concept| concept == "Filtro por responsable")
        );
        assert!(
            !concepts(&without_responsible, ReportGuideFormat::Spreadsheet)
                .iter()
                .any(|concept| concept == "Filtro por responsable")
        );
    }

    #[test]
    fn quoted_samples_wraps_each_value() {
        let samples = vec!["N/A".to_string(), "pendiente".to_string()];
        assert_eq!(quoted_samples(&samples), "«N/A», «pendiente»");
    }
}
