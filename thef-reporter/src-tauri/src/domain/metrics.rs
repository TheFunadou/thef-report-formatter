use crate::domain::models::DimensionCategory;
use crate::domain::normalization::{normalize_display, normalize_header, normalize_key};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub const STATUS_DIMENSION: &str = "status";
pub const PRIORITY_DIMENSION: &str = "priority";
pub const SOURCE_DIMENSION: &str = "source";
pub const MEDIUM_DIMENSION: &str = "medium";

const MISSING_KEY: &str = "__missing";
const UNCATALOGUED_KEY: &str = "__uncatalogued";
const UNCATALOGUED_LABEL: &str = "Sin catalogar";
const UNCATALOGUED_COLOR: &str = "#6B7280";
const MISSING_COLOR: &str = "#9CA3AF";
const MAX_SAMPLES: usize = 5;

const STATUS_ALIASES: &[&str] = &["estatus", "status", "estado", "etapa", "situacion"];
const PRIORITY_ALIASES: &[&str] = &["prioridad", "priority"];
const SOURCE_ALIASES: &[&str] = &["origen", "source", "plataforma"];
const MEDIUM_ALIASES: &[&str] = &["medio", "medium", "medio de captacion", "captacion"];
const RESPONSIBLE_ALIASES: &[&str] = &["responsable", "vendedor", "asesor", "agente", "ejecutivo"];
const PRODUCT_ALIASES: &[&str] = &["producto", "productos"];
const ESTIMATED_VALUE_ALIASES: &[&str] = &["valor_estimado", "valor estimado"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BucketKind {
    Category,
    Uncatalogued,
    Missing,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedColumns {
    pub status: Option<String>,
    pub priority: Option<String>,
    pub source: Option<String>,
    pub medium: Option<String>,
    pub responsible: Option<String>,
    pub product: Option<String>,
    pub estimated_value: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryCount {
    pub key: String,
    pub label: String,
    pub color_hex: String,
    pub count: usize,
    pub is_conversion: bool,
    pub kind: BucketKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DimensionBreakdown {
    pub dimension: String,
    pub column: Option<String>,
    pub buckets: Vec<CategoryCount>,
    pub uncatalogued_count: usize,
    pub missing_count: usize,
}

impl DimensionBreakdown {
    pub fn total(&self) -> usize {
        self.buckets.iter().map(|bucket| bucket.count).sum()
    }
}

/// Share of one group over the section total, as a 0..1 fraction.
///
/// The commercial analysis uses this for "participación" columns: leads per
/// responsible over all leads, or conversions per group over all conversions.
/// A zero denominator yields `0.0` instead of a division by zero.
pub fn share_of_total(part: usize, total: usize) -> f64 {
    if total == 0 {
        0.0
    } else {
        part as f64 / total as f64
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupCount {
    pub label: String,
    pub total: usize,
    pub conversions: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupBreakdown {
    pub label: String,
    pub total: usize,
    pub conversions: usize,
    pub buckets: Vec<CategoryCount>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EstimatedValueMetrics {
    pub column: String,
    pub valid_count: usize,
    pub empty_count: usize,
    pub invalid_count: usize,
    pub sum: Option<f64>,
    pub average: Option<f64>,
    pub invalid_samples: Vec<String>,
}

/// Estimated value grouped by the status bucket of each included record.
///
/// A status with no valid amounts keeps `sum = None`; only categories that
/// actually contain records are present, so the counts reconcile with the
/// included rows without inventing zeroes for unused statuses.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EstimatedValueByStatus {
    pub label: String,
    pub color_hex: String,
    pub sum: Option<f64>,
    pub valid_count: usize,
    pub empty_count: usize,
    pub invalid_count: usize,
}

/// Estimated value grouped by product.
///
/// Every product keeps the same key, label and color used by the commercial
/// product tables. `sum` stays `None` when the product has no valid amounts;
/// empty and invalid cells are counted separately and never treated as zero.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EstimatedValueByProduct {
    pub key: String,
    pub label: String,
    pub color_hex: String,
    pub sum: Option<f64>,
    pub valid_count: usize,
    pub empty_count: usize,
    pub invalid_count: usize,
}

/// One category inside a responsible detail block.
///
/// `total` counts records and `conversions` counts conversion records for the
/// same responsible and bucket, so both dimensions reconcile with the group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResponsibleBucketCount {
    pub key: String,
    pub label: String,
    pub color_hex: String,
    pub total: usize,
    pub conversions: usize,
}

/// Aggregated detail for one responsible, used by the PDF executive report and
/// by the hidden XLSX filter sheet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResponsibleDetail {
    pub label: String,
    pub total: usize,
    pub conversions: usize,
    pub status: Vec<ResponsibleBucketCount>,
    pub priority: Vec<ResponsibleBucketCount>,
    pub source: Vec<ResponsibleBucketCount>,
    pub medium: Vec<ResponsibleBucketCount>,
    pub product: Vec<ResponsibleBucketCount>,
    pub estimated_value: Option<EstimatedValueMetrics>,
    pub estimated_by_status: Vec<EstimatedValueByStatus>,
    pub estimated_by_product: Vec<EstimatedValueByProduct>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportMetrics {
    pub total_records: usize,
    pub conversion_records: usize,
    pub conversion_rate: Option<f64>,
    pub status: DimensionBreakdown,
    pub priority: DimensionBreakdown,
    pub source: DimensionBreakdown,
    pub medium: DimensionBreakdown,
    pub detected_columns: DetectedColumns,
    /// Total records per responsible, independent of whether a status column
    /// exists. Used by the "leads per agent" report.
    pub records_by_responsible: Option<Vec<GroupCount>>,
    pub conversions_by_responsible: Option<Vec<GroupCount>>,
    pub conversions_by_product: Option<Vec<GroupCount>>,
    pub conversions_by_source: Option<Vec<GroupCount>>,
    pub conversions_by_medium: Option<Vec<GroupCount>>,
    pub conversions_by_priority: Option<Vec<GroupCount>>,
    pub status_by_responsible: Option<Vec<GroupBreakdown>>,
    pub priority_by_responsible: Option<Vec<GroupBreakdown>>,
    pub responsible_details: Option<Vec<ResponsibleDetail>>,
    pub estimated_value: Option<EstimatedValueMetrics>,
    pub estimated_value_by_status: Option<Vec<EstimatedValueByStatus>>,
    pub estimated_value_by_product: Option<Vec<EstimatedValueByProduct>>,
    pub warnings: Vec<String>,
}

impl ReportMetrics {
    /// Verifies that every breakdown and cross-tab reconciles with the included
    /// rows. The engine calls this before returning, so a mismatch is a bug in
    /// the analysis rather than a data warning.
    pub fn validate(&self) -> Result<(), String> {
        let mut errors: Vec<String> = Vec::new();

        if self.conversion_records > self.total_records {
            errors.push(format!(
                "Las conversiones ({}) superan el total de registros ({}).",
                self.conversion_records, self.total_records
            ));
        }

        for (label, breakdown) in [
            ("estatus", &self.status),
            ("prioridad", &self.priority),
            ("origen", &self.source),
            ("medio", &self.medium),
        ] {
            if breakdown.column.is_some() {
                let total = breakdown.total();
                if total != self.total_records {
                    errors.push(format!(
                        "El desglose por {label} suma {total} registros, pero el total es {}.",
                        self.total_records
                    ));
                }
            }
        }

        if self.status.column.is_some() {
            let conversion_buckets: usize = self
                .status
                .buckets
                .iter()
                .filter(|bucket| bucket.is_conversion)
                .map(|bucket| bucket.count)
                .sum();
            if conversion_buckets != self.conversion_records {
                errors.push(format!(
                    "Las conversiones del desglose de estatus ({conversion_buckets}) no coinciden con el total de conversiones ({}).",
                    self.conversion_records
                ));
            }
        }

        if let Some(rate) = self.conversion_rate {
            if self.total_records == 0 {
                errors.push("La tasa de venta no puede existir sin registros.".into());
            } else {
                let expected = self.conversion_records as f64 / self.total_records as f64 * 100.0;
                if (rate - expected).abs() > 1e-9 {
                    errors.push(format!(
                        "La tasa de venta ({rate:.4}) no coincide con el cálculo esperado ({expected:.4})."
                    ));
                }
            }
        }

        check_group_counts(
            "leads por responsable",
            &self.records_by_responsible,
            self.total_records,
            self.conversion_records,
            &mut errors,
        );
        check_group_counts(
            "responsable",
            &self.conversions_by_responsible,
            self.total_records,
            self.conversion_records,
            &mut errors,
        );
        check_group_counts(
            "producto",
            &self.conversions_by_product,
            self.total_records,
            self.conversion_records,
            &mut errors,
        );
        check_group_counts(
            "origen",
            &self.conversions_by_source,
            self.total_records,
            self.conversion_records,
            &mut errors,
        );
        check_group_counts(
            "medio",
            &self.conversions_by_medium,
            self.total_records,
            self.conversion_records,
            &mut errors,
        );
        check_group_counts(
            "prioridad",
            &self.conversions_by_priority,
            self.total_records,
            self.conversion_records,
            &mut errors,
        );
        check_group_breakdowns(
            "estatus por responsable",
            &self.status_by_responsible,
            self.total_records,
            self.conversion_records,
            true,
            &mut errors,
        );
        check_group_breakdowns(
            "prioridad por responsable",
            &self.priority_by_responsible,
            self.total_records,
            self.conversion_records,
            false,
            &mut errors,
        );

        if let Some(details) = &self.responsible_details {
            check_responsible_details(details, self, &mut errors);
        }

        if let Some(estimated) = &self.estimated_value {
            let total = estimated.valid_count + estimated.empty_count + estimated.invalid_count;
            if total != self.total_records {
                errors.push(format!(
                    "El valor de cotización clasificó {total} registros, pero el total es {}.",
                    self.total_records
                ));
            }
        }

        if let Some(by_status) = &self.estimated_value_by_status {
            let classified: usize = by_status
                .iter()
                .map(|group| group.valid_count + group.empty_count + group.invalid_count)
                .sum();
            if classified != self.total_records {
                errors.push(format!(
                    "El valor de cotización por estatus clasificó {classified} registros, pero el total es {}.",
                    self.total_records
                ));
            }

            if let Some(overall) = &self.estimated_value {
                let valid: usize = by_status.iter().map(|group| group.valid_count).sum();
                if valid != overall.valid_count {
                    errors.push(format!(
                        "El valor de cotización por estatus suma {valid} valores válidos, pero el total es {}.",
                        overall.valid_count
                    ));
                }

                let sum: f64 = by_status.iter().filter_map(|group| group.sum).sum();
                if let Some(expected) = overall.sum {
                    let tolerance = 1e-6 * expected.abs().max(1.0);
                    if (sum - expected).abs() > tolerance {
                        errors.push(format!(
                            "El valor de cotización por estatus suma {sum:.4}, pero el total es {expected:.4}."
                        ));
                    }
                }
            }
        }

        if let Some(by_product) = &self.estimated_value_by_product {
            let classified: usize = by_product
                .iter()
                .map(|group| group.valid_count + group.empty_count + group.invalid_count)
                .sum();
            if classified != self.total_records {
                errors.push(format!(
                    "El valor de cotización por producto clasificó {classified} registros, pero el total es {}.",
                    self.total_records
                ));
            }

            if let Some(overall) = &self.estimated_value {
                let valid: usize = by_product.iter().map(|group| group.valid_count).sum();
                let empty: usize = by_product.iter().map(|group| group.empty_count).sum();
                let invalid: usize = by_product.iter().map(|group| group.invalid_count).sum();
                if valid != overall.valid_count
                    || empty != overall.empty_count
                    || invalid != overall.invalid_count
                {
                    errors.push(
                        "Los valores válidos, vacíos o inválidos por producto no coinciden con el total."
                            .into(),
                    );
                }

                let sum: f64 = by_product.iter().filter_map(|group| group.sum).sum();
                if let Some(expected) = overall.sum {
                    let tolerance = 1e-6 * expected.abs().max(1.0);
                    if (sum - expected).abs() > tolerance {
                        errors.push(format!(
                            "El valor de cotización por producto suma {sum:.4}, pero el total es {expected:.4}."
                        ));
                    }
                }
            }
        }

        if errors.is_empty() {
            Ok(())
        } else {
            Err(format!(
                "No se pudieron reconciliar las métricas: {}",
                errors.join(" ")
            ))
        }
    }
}

fn check_group_counts(
    label: &str,
    groups: &Option<Vec<GroupCount>>,
    total_records: usize,
    conversion_records: usize,
    errors: &mut Vec<String>,
) {
    let Some(groups) = groups else {
        return;
    };

    let total: usize = groups.iter().map(|group| group.total).sum();
    let conversions: usize = groups.iter().map(|group| group.conversions).sum();

    if total != total_records {
        errors.push(format!(
            "El cruce por {label} suma {total} registros, pero el total es {total_records}."
        ));
    }
    if conversions != conversion_records {
        errors.push(format!(
            "El cruce por {label} suma {conversions} conversiones, pero el total es {conversion_records}."
        ));
    }
    if groups.iter().any(|group| group.conversions > group.total) {
        errors.push(format!(
            "El cruce por {label} tiene conversiones mayores que sus registros."
        ));
    }
}

fn check_group_breakdowns(
    label: &str,
    groups: &Option<Vec<GroupBreakdown>>,
    total_records: usize,
    conversion_records: usize,
    check_bucket_conversions: bool,
    errors: &mut Vec<String>,
) {
    let Some(groups) = groups else {
        return;
    };

    let total: usize = groups.iter().map(|group| group.total).sum();
    let conversions: usize = groups.iter().map(|group| group.conversions).sum();

    if total != total_records {
        errors.push(format!(
            "El cruce {label} suma {total} registros, pero el total es {total_records}."
        ));
    }
    if conversions != conversion_records {
        errors.push(format!(
            "El cruce {label} suma {conversions} conversiones, pero el total es {conversion_records}."
        ));
    }

    for group in groups {
        let bucket_total: usize = group.buckets.iter().map(|bucket| bucket.count).sum();
        if bucket_total != group.total {
            errors.push(format!(
                "El grupo «{}» del cruce {label} suma {bucket_total} registros, pero declara {}.",
                group.label, group.total
            ));
        }

        if check_bucket_conversions {
            let bucket_conversions: usize = group
                .buckets
                .iter()
                .filter(|bucket| bucket.is_conversion)
                .map(|bucket| bucket.count)
                .sum();
            if bucket_conversions != group.conversions {
                errors.push(format!(
                    "El grupo «{}» del cruce {label} suma {bucket_conversions} conversiones, pero declara {}.",
                    group.label, group.conversions
                ));
            }
        }
    }
}

fn check_responsible_details(
    details: &[ResponsibleDetail],
    metrics: &ReportMetrics,
    errors: &mut Vec<String>,
) {
    let total: usize = details.iter().map(|detail| detail.total).sum();
    if total != metrics.total_records {
        errors.push(format!(
            "El detalle por responsable suma {total} registros, pero el total es {}.",
            metrics.total_records
        ));
    }

    let conversions: usize = details.iter().map(|detail| detail.conversions).sum();
    if conversions != metrics.conversion_records {
        errors.push(format!(
            "El detalle por responsable suma {conversions} conversiones, pero el total es {}.",
            metrics.conversion_records
        ));
    }

    for detail in details {
        if detail.conversions > detail.total {
            errors.push(format!(
                "El responsable «{}» declara más conversiones que registros.",
                detail.label
            ));
        }

        let dimensions = [
            ("estatus", &detail.status, metrics.status.column.is_some()),
            (
                "prioridad",
                &detail.priority,
                metrics.priority.column.is_some(),
            ),
            ("origen", &detail.source, metrics.source.column.is_some()),
            ("medio", &detail.medium, metrics.medium.column.is_some()),
            (
                "producto",
                &detail.product,
                metrics.detected_columns.product.is_some(),
            ),
        ];

        for (label, buckets, required) in dimensions {
            if !required {
                continue;
            }

            let bucket_total: usize = buckets.iter().map(|bucket| bucket.total).sum();
            if bucket_total != detail.total {
                errors.push(format!(
                    "El detalle por {label} de «{}» suma {bucket_total} registros, pero declara {}.",
                    detail.label, detail.total
                ));
            }

            let bucket_conversions: usize = buckets.iter().map(|bucket| bucket.conversions).sum();
            if bucket_conversions != detail.conversions {
                errors.push(format!(
                    "El detalle por {label} de «{}» suma {bucket_conversions} conversiones, pero declara {}.",
                    detail.label, detail.conversions
                ));
            }
        }

        if let Some(estimated) = &detail.estimated_value {
            let classified =
                estimated.valid_count + estimated.empty_count + estimated.invalid_count;
            if classified != detail.total {
                errors.push(format!(
                    "El valor de cotización de «{}» clasificó {classified} registros, pero declara {}.",
                    detail.label, detail.total
                ));
            }

            if metrics.status.column.is_some() {
                let by_status_classified: usize = detail
                    .estimated_by_status
                    .iter()
                    .map(|group| group.valid_count + group.empty_count + group.invalid_count)
                    .sum();
                if by_status_classified != detail.total {
                    errors.push(format!(
                        "El valor de cotización por estatus de «{}» clasificó {by_status_classified} registros, pero declara {}.",
                        detail.label, detail.total
                    ));
                }

                let by_status_valid: usize = detail
                    .estimated_by_status
                    .iter()
                    .map(|group| group.valid_count)
                    .sum();
                if by_status_valid != estimated.valid_count {
                    errors.push(format!(
                        "El valor de cotización por estatus de «{}» suma {by_status_valid} valores válidos, pero declara {}.",
                        detail.label, estimated.valid_count
                    ));
                }
            }

            if metrics.detected_columns.product.is_some() {
                let by_product_classified: usize = detail
                    .estimated_by_product
                    .iter()
                    .map(|group| group.valid_count + group.empty_count + group.invalid_count)
                    .sum();
                if by_product_classified != detail.total {
                    errors.push(format!(
                        "El valor de cotización por producto de «{}» clasificó {by_product_classified} registros, pero declara {}.",
                        detail.label, detail.total
                    ));
                }

                let by_product_valid: usize = detail
                    .estimated_by_product
                    .iter()
                    .map(|group| group.valid_count)
                    .sum();
                let by_product_empty: usize = detail
                    .estimated_by_product
                    .iter()
                    .map(|group| group.empty_count)
                    .sum();
                let by_product_invalid: usize = detail
                    .estimated_by_product
                    .iter()
                    .map(|group| group.invalid_count)
                    .sum();
                if by_product_valid != estimated.valid_count
                    || by_product_empty != estimated.empty_count
                    || by_product_invalid != estimated.invalid_count
                {
                    errors.push(format!(
                        "Los valores válidos, vacíos o inválidos por producto de «{}» no coinciden con su total.",
                        detail.label
                    ));
                }

                let by_product_sum: f64 = detail
                    .estimated_by_product
                    .iter()
                    .filter_map(|group| group.sum)
                    .sum();
                if let Some(expected) = estimated.sum {
                    let tolerance = 1e-6 * expected.abs().max(1.0);
                    if (by_product_sum - expected).abs() > tolerance {
                        errors.push(format!(
                            "El valor de cotización por producto de «{}» suma {by_product_sum:.4}, pero declara {expected:.4}.",
                            detail.label
                        ));
                    }
                }
            }
        }
    }

    if let Some(overall) = &metrics.estimated_value {
        let detail_valid: usize = details
            .iter()
            .filter_map(|detail| detail.estimated_value.as_ref())
            .map(|estimated| estimated.valid_count)
            .sum();
        if detail_valid != overall.valid_count {
            errors.push(format!(
                "El valor de cotización por responsable suma {detail_valid} valores válidos, pero el total es {}.",
                overall.valid_count
            ));
        }

        let detail_empty: usize = details
            .iter()
            .filter_map(|detail| detail.estimated_value.as_ref())
            .map(|estimated| estimated.empty_count)
            .sum();
        let detail_invalid: usize = details
            .iter()
            .filter_map(|detail| detail.estimated_value.as_ref())
            .map(|estimated| estimated.invalid_count)
            .sum();
        if detail_empty != overall.empty_count || detail_invalid != overall.invalid_count {
            errors.push(
                "Los valores vacíos o inválidos por responsable no coinciden con el total.".into(),
            );
        }

        let detail_sum: f64 = details
            .iter()
            .filter_map(|detail| detail.estimated_value.as_ref())
            .filter_map(|estimated| estimated.sum)
            .sum();
        if let Some(expected) = overall.sum {
            let tolerance = 1e-6 * expected.abs().max(1.0);
            if (detail_sum - expected).abs() > tolerance {
                errors.push(format!(
                    "El valor de cotización por responsable suma {detail_sum:.4}, pero el total es {expected:.4}."
                ));
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ColumnRef {
    index: usize,
    header: String,
}

#[derive(Debug, Clone, Default)]
struct ColumnMapping {
    status: Option<ColumnRef>,
    priority: Option<ColumnRef>,
    source: Option<ColumnRef>,
    medium: Option<ColumnRef>,
    responsible: Option<ColumnRef>,
    product: Option<ColumnRef>,
    estimated_value: Option<ColumnRef>,
}

impl ColumnMapping {
    fn detected_columns(&self) -> DetectedColumns {
        DetectedColumns {
            status: self.status.as_ref().map(|column| column.header.clone()),
            priority: self.priority.as_ref().map(|column| column.header.clone()),
            source: self.source.as_ref().map(|column| column.header.clone()),
            medium: self.medium.as_ref().map(|column| column.header.clone()),
            responsible: self
                .responsible
                .as_ref()
                .map(|column| column.header.clone()),
            product: self.product.as_ref().map(|column| column.header.clone()),
            estimated_value: self
                .estimated_value
                .as_ref()
                .map(|column| column.header.clone()),
        }
    }
}

fn detect_columns(headers: &[String], warnings: &mut Vec<String>) -> ColumnMapping {
    let mut by_key: HashMap<String, ColumnRef> = HashMap::new();

    for (index, header) in headers.iter().enumerate() {
        let key = normalize_header(header);
        if key.is_empty() {
            continue;
        }

        let column = ColumnRef {
            index,
            header: header.trim().to_string(),
        };

        if let Some(existing) = by_key.get(&key) {
            warnings.push(format!(
                "Los encabezados «{}» y «{}» son equivalentes; se usará «{}».",
                existing.header, column.header, existing.header
            ));
            continue;
        }

        by_key.insert(key, column);
    }

    let status = resolve_column(&by_key, STATUS_ALIASES, "estatus", warnings);
    let priority = resolve_column(&by_key, PRIORITY_ALIASES, "prioridad", warnings);
    let source = resolve_column(&by_key, SOURCE_ALIASES, "origen", warnings);
    let medium = resolve_column(&by_key, MEDIUM_ALIASES, "medio", warnings);
    let responsible = resolve_column(&by_key, RESPONSIBLE_ALIASES, "responsable", warnings);
    let product = resolve_column(&by_key, PRODUCT_ALIASES, "producto", warnings);
    let estimated_value =
        resolve_column(&by_key, ESTIMATED_VALUE_ALIASES, "valor_estimado", warnings);

    if status.is_none() {
        warnings.push(
            "No se encontró la columna «estatus»; no se generó el desglose por estatus ni la tasa de venta."
                .into(),
        );
    }
    if priority.is_none() {
        warnings.push(
            "No se encontró la columna «prioridad»; se omitió el desglose por prioridad.".into(),
        );
    }
    if source.is_none() {
        warnings
            .push("No se encontró la columna «origen»; se omitió el desglose por origen.".into());
    }
    if medium.is_none() {
        warnings.push("No se encontró la columna «medio»; se omitió el desglose por medio.".into());
    }
    if responsible.is_none() {
        warnings.push(
            "No se encontró la columna «responsable»; se omitieron los cruces por responsable."
                .into(),
        );
    }
    if product.is_none() {
        warnings.push(
            "No se encontró la columna «producto»; se omitieron los cruces por producto.".into(),
        );
    }
    if estimated_value.is_none() {
        warnings.push(
            "No se encontró la columna «valor_estimado»; no se calculó el valor de cotización."
                .into(),
        );
    }

    ColumnMapping {
        status,
        priority,
        source,
        medium,
        responsible,
        product,
        estimated_value,
    }
}

fn resolve_column(
    by_key: &HashMap<String, ColumnRef>,
    aliases: &[&str],
    field_label: &str,
    warnings: &mut Vec<String>,
) -> Option<ColumnRef> {
    let mut found: Vec<ColumnRef> = Vec::new();

    for alias in aliases {
        let key = normalize_header(alias);
        if let Some(column) = by_key.get(&key)
            && !found.iter().any(|existing| existing.index == column.index)
        {
            found.push(column.clone());
        }
    }

    if found.len() > 1 {
        let names = found
            .iter()
            .map(|column| format!("«{}»", column.header))
            .collect::<Vec<_>>()
            .join(", ");
        warnings.push(format!(
            "Se encontraron varias columnas para «{field_label}»: {names}; se usará «{}».",
            found[0].header
        ));
    }

    found.into_iter().next()
}

#[derive(Debug, Clone)]
struct CategoryEntry {
    key: String,
    label: String,
    color_hex: String,
    is_conversion: bool,
    count: usize,
}

#[derive(Debug, Clone)]
struct Observed {
    key: String,
    is_conversion: bool,
}

impl Observed {
    fn from_entry(entry: &CategoryEntry) -> Self {
        Self {
            key: entry.key.clone(),
            is_conversion: entry.is_conversion,
        }
    }

    fn synthetic(key: &str) -> Self {
        Self {
            key: key.to_string(),
            is_conversion: false,
        }
    }
}

struct DimensionIndex {
    dimension: &'static str,
    entries: Vec<CategoryEntry>,
    lookup: HashMap<String, usize>,
    missing_label: &'static str,
    missing_count: usize,
    uncatalogued_count: usize,
    uncatalogued_samples: Vec<String>,
    uncatalogued_sample_keys: HashSet<String>,
    missing_mapped: bool,
}

impl DimensionIndex {
    fn new(
        dimension: &'static str,
        categories: &[DimensionCategory],
        missing_label: &'static str,
        warnings: &mut Vec<String>,
    ) -> Self {
        let mut filtered: Vec<&DimensionCategory> = categories
            .iter()
            .filter(|category| category.dimension == dimension)
            .collect();
        filtered.sort_by(|left, right| {
            left.sort_order
                .cmp(&right.sort_order)
                .then_with(|| left.display_name.cmp(&right.display_name))
        });

        let mut entries: Vec<CategoryEntry> = Vec::new();
        let mut lookup: HashMap<String, usize> = HashMap::new();

        for category in filtered {
            let key = normalize_key(&category.match_value);
            if key.is_empty() {
                warnings.push(format!(
                    "La categoría «{}» de {dimension} no tiene un valor de coincidencia válido; se omitió.",
                    category.display_name
                ));
                continue;
            }

            if let Some(existing_index) = lookup.get(&key).copied() {
                let existing_label = entries[existing_index].label.clone();
                warnings.push(format!(
                    "Las categorías «{}» y «{}» de {dimension} coinciden al normalizar «{key}»; se usarán los valores de «{}».",
                    existing_label, category.display_name, existing_label
                ));
                continue;
            }

            let index = entries.len();
            lookup.insert(key.clone(), index);
            entries.push(CategoryEntry {
                key,
                label: category.display_name.clone(),
                color_hex: category.color_hex.clone(),
                // Conversion is a status-only concept. Ignore the flag on the
                // other dimensions even if a database row carries it.
                is_conversion: dimension == STATUS_DIMENSION && category.is_conversion,
                count: 0,
            });
        }

        let missing_mapped = lookup.contains_key(&normalize_key(missing_label));

        Self {
            dimension,
            entries,
            lookup,
            missing_label,
            missing_count: 0,
            uncatalogued_count: 0,
            uncatalogued_samples: Vec::new(),
            uncatalogued_sample_keys: HashSet::new(),
            missing_mapped,
        }
    }

    fn record_value(&mut self, value: &str) -> Observed {
        let trimmed = value.trim();

        if trimmed.is_empty() {
            self.missing_count += 1;

            if self.missing_mapped
                && let Some(index) = self.lookup.get(&normalize_key(self.missing_label)).copied()
            {
                self.entries[index].count += 1;
                return Observed::from_entry(&self.entries[index]);
            }

            return Observed::synthetic(MISSING_KEY);
        }

        let key = normalize_key(trimmed);

        if let Some(index) = self.lookup.get(&key).copied() {
            self.entries[index].count += 1;
            return Observed::from_entry(&self.entries[index]);
        }

        self.uncatalogued_count += 1;
        if self.uncatalogued_samples.len() < MAX_SAMPLES
            && self.uncatalogued_sample_keys.insert(key)
        {
            self.uncatalogued_samples.push(normalize_display(trimmed));
        }

        Observed::synthetic(UNCATALOGUED_KEY)
    }

    fn into_breakdown(
        self,
        column: Option<String>,
        warnings: &mut Vec<String>,
    ) -> DimensionBreakdown {
        if column.is_none() {
            return DimensionBreakdown {
                dimension: self.dimension.to_string(),
                column: None,
                buckets: Vec::new(),
                uncatalogued_count: 0,
                missing_count: 0,
            };
        }

        let mut buckets: Vec<CategoryCount> = self
            .entries
            .iter()
            .map(|entry| CategoryCount {
                key: entry.key.clone(),
                label: entry.label.clone(),
                color_hex: entry.color_hex.clone(),
                count: entry.count,
                is_conversion: entry.is_conversion,
                kind: BucketKind::Category,
            })
            .collect();

        if self.missing_count > 0 && !self.missing_mapped {
            buckets.push(CategoryCount {
                key: MISSING_KEY.into(),
                label: self.missing_label.into(),
                color_hex: MISSING_COLOR.into(),
                count: self.missing_count,
                is_conversion: false,
                kind: BucketKind::Missing,
            });
        }

        if self.uncatalogued_count > 0 {
            buckets.push(CategoryCount {
                key: UNCATALOGUED_KEY.into(),
                label: UNCATALOGUED_LABEL.into(),
                color_hex: UNCATALOGUED_COLOR.into(),
                count: self.uncatalogued_count,
                is_conversion: false,
                kind: BucketKind::Uncatalogued,
            });

            let sample_suffix = if self.uncatalogued_samples.is_empty() {
                String::new()
            } else {
                format!(": {}", self.uncatalogued_samples.join(", "))
            };
            let column_label = column.as_deref().unwrap_or(self.dimension);
            warnings.push(format!(
                "{} registro(s) tienen valores no catalogados en «{}»{}.",
                self.uncatalogued_count, column_label, sample_suffix
            ));
        }

        DimensionBreakdown {
            dimension: self.dimension.to_string(),
            column,
            buckets,
            uncatalogued_count: self.uncatalogued_count,
            missing_count: self.missing_count,
        }
    }
}

#[derive(Debug, Default)]
struct ResponsibleGroup {
    label: String,
    total: usize,
    conversions: usize,
    status_counts: HashMap<String, usize>,
    priority_counts: HashMap<String, usize>,
    source_counts: HashMap<String, usize>,
    medium_counts: HashMap<String, usize>,
    product_counts: HashMap<String, usize>,
    source_conversions: HashMap<String, usize>,
    medium_conversions: HashMap<String, usize>,
    priority_conversions: HashMap<String, usize>,
    product_conversions: HashMap<String, usize>,
    estimated_value: EstimatedValueAccumulator,
    estimated_by_status: HashMap<String, EstimatedValueAccumulator>,
    estimated_by_product: HashMap<String, EstimatedValueAccumulator>,
}

impl ResponsibleGroup {
    fn new(label: String) -> Self {
        Self {
            label,
            ..Self::default()
        }
    }
}

#[derive(Debug, Default)]
struct ProductGroup {
    key: String,
    label: String,
    total: usize,
    conversions: usize,
    estimated_value: EstimatedValueAccumulator,
}

/// Product columns needed by the responsible details. Colors are assigned by
/// sorted position so the same CSV produces the same workbook every time.
#[derive(Debug, Clone)]
struct ProductTemplate {
    key: String,
    label: String,
    color_hex: String,
}

const PRODUCT_COLORS: &[&str] = &[
    "#0F766E", "#7C3AED", "#DB2777", "#EA580C", "#2563EB", "#65A30D", "#0891B2", "#9333EA",
    "#DC2626", "#475569",
];

struct ResponsibleTemplates<'a> {
    status: &'a [CategoryCount],
    priority: &'a [CategoryCount],
    source: &'a [CategoryCount],
    medium: &'a [CategoryCount],
    product: &'a [ProductTemplate],
    estimated_column: Option<&'a str>,
    has_status: bool,
    has_product: bool,
}

#[derive(Debug, Default)]
struct EstimatedValueAccumulator {
    sum: f64,
    valid_count: usize,
    empty_count: usize,
    invalid_count: usize,
}

impl EstimatedValueAccumulator {
    fn classify(&mut self, raw: &str) {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            self.empty_count += 1;
        } else if let Some(value) = parse_estimated_value(trimmed) {
            self.valid_count += 1;
            self.sum += value;
        } else {
            self.invalid_count += 1;
        }
    }

    fn total(&self) -> usize {
        self.valid_count + self.empty_count + self.invalid_count
    }
}

impl ProductGroup {
    fn new(key: String, label: String) -> Self {
        Self {
            key,
            label,
            ..Self::default()
        }
    }
}

pub struct MetricsEngine;

impl MetricsEngine {
    pub fn analyze(
        headers: &[String],
        rows: &[Vec<String>],
        categories: &[DimensionCategory],
    ) -> Result<ReportMetrics, String> {
        let total_records = rows.len();
        let mut warnings: Vec<String> = Vec::new();
        let mapping = detect_columns(headers, &mut warnings);

        let mut status =
            DimensionIndex::new(STATUS_DIMENSION, categories, "Sin estatus", &mut warnings);
        let mut priority =
            DimensionIndex::new(PRIORITY_DIMENSION, categories, "Sin dato", &mut warnings);
        let mut source =
            DimensionIndex::new(SOURCE_DIMENSION, categories, "Sin dato", &mut warnings);
        let mut medium =
            DimensionIndex::new(MEDIUM_DIMENSION, categories, "Sin dato", &mut warnings);

        let mut responsible_groups: HashMap<String, ResponsibleGroup> = HashMap::new();
        let mut product_groups: HashMap<String, ProductGroup> = HashMap::new();
        let mut source_conversions: HashMap<String, usize> = HashMap::new();
        let mut medium_conversions: HashMap<String, usize> = HashMap::new();
        let mut priority_conversions: HashMap<String, usize> = HashMap::new();
        let mut estimated_by_status: HashMap<String, EstimatedValueAccumulator> = HashMap::new();

        for row in rows {
            let status_observed = mapping
                .status
                .as_ref()
                .map(|column| status.record_value(cell(row, column.index)));
            let priority_observed = mapping
                .priority
                .as_ref()
                .map(|column| priority.record_value(cell(row, column.index)));
            let source_observed = mapping
                .source
                .as_ref()
                .map(|column| source.record_value(cell(row, column.index)));
            let medium_observed = mapping
                .medium
                .as_ref()
                .map(|column| medium.record_value(cell(row, column.index)));

            if let (Some(observed), Some(column)) = (&status_observed, &mapping.estimated_value) {
                estimated_by_status
                    .entry(observed.key.clone())
                    .or_default()
                    .classify(cell(row, column.index));
            }

            let is_conversion = status_observed
                .as_ref()
                .is_some_and(|observed| observed.is_conversion);

            let product_value = mapping.product.as_ref().map(|column| {
                let raw = cell(row, column.index);
                let key = normalize_key(raw);
                let label = if key.is_empty() {
                    "Sin producto".to_string()
                } else {
                    normalize_display(raw)
                };
                (key, label)
            });

            if let Some(column) = &mapping.responsible {
                let raw = cell(row, column.index);
                let key = normalize_key(raw);
                let label = if key.is_empty() {
                    "Sin responsable".to_string()
                } else {
                    normalize_display(raw)
                };

                let group = responsible_groups
                    .entry(key)
                    .or_insert_with(|| ResponsibleGroup::new(label));
                group.total += 1;

                if let Some(observed) = &status_observed {
                    *group.status_counts.entry(observed.key.clone()).or_insert(0) += 1;
                }
                if let Some(observed) = &priority_observed {
                    *group
                        .priority_counts
                        .entry(observed.key.clone())
                        .or_insert(0) += 1;
                }
                if let Some(observed) = &source_observed {
                    *group.source_counts.entry(observed.key.clone()).or_insert(0) += 1;
                }
                if let Some(observed) = &medium_observed {
                    *group.medium_counts.entry(observed.key.clone()).or_insert(0) += 1;
                }
                if let Some((product_key, _)) = &product_value {
                    *group.product_counts.entry(product_key.clone()).or_insert(0) += 1;
                }

                if let Some(column) = &mapping.estimated_value {
                    let raw = cell(row, column.index);
                    group.estimated_value.classify(raw);
                    if let Some(observed) = &status_observed {
                        group
                            .estimated_by_status
                            .entry(observed.key.clone())
                            .or_default()
                            .classify(raw);
                    }
                    if let Some((product_key, _)) = &product_value {
                        group
                            .estimated_by_product
                            .entry(product_key.clone())
                            .or_default()
                            .classify(raw);
                    }
                }

                if is_conversion {
                    group.conversions += 1;
                    if let Some(observed) = &source_observed {
                        *group
                            .source_conversions
                            .entry(observed.key.clone())
                            .or_insert(0) += 1;
                    }
                    if let Some(observed) = &medium_observed {
                        *group
                            .medium_conversions
                            .entry(observed.key.clone())
                            .or_insert(0) += 1;
                    }
                    if let Some(observed) = &priority_observed {
                        *group
                            .priority_conversions
                            .entry(observed.key.clone())
                            .or_insert(0) += 1;
                    }
                    if let Some((product_key, _)) = &product_value {
                        *group
                            .product_conversions
                            .entry(product_key.clone())
                            .or_insert(0) += 1;
                    }
                }
            }

            if let Some((key, label)) = product_value {
                let group = product_groups
                    .entry(key.clone())
                    .or_insert_with(|| ProductGroup::new(key, label));
                group.total += 1;
                if is_conversion {
                    group.conversions += 1;
                }
                if let Some(column) = &mapping.estimated_value {
                    group.estimated_value.classify(cell(row, column.index));
                }
            }

            if is_conversion {
                if let Some(observed) = &source_observed {
                    *source_conversions.entry(observed.key.clone()).or_insert(0) += 1;
                }
                if let Some(observed) = &medium_observed {
                    *medium_conversions.entry(observed.key.clone()).or_insert(0) += 1;
                }
                if let Some(observed) = &priority_observed {
                    *priority_conversions
                        .entry(observed.key.clone())
                        .or_insert(0) += 1;
                }
            }
        }

        let status_column = mapping.status.as_ref().map(|column| column.header.clone());
        let priority_column = mapping
            .priority
            .as_ref()
            .map(|column| column.header.clone());
        let source_column = mapping.source.as_ref().map(|column| column.header.clone());
        let medium_column = mapping.medium.as_ref().map(|column| column.header.clone());

        let status_breakdown = status.into_breakdown(status_column, &mut warnings);
        let priority_breakdown = priority.into_breakdown(priority_column, &mut warnings);
        let source_breakdown = source.into_breakdown(source_column, &mut warnings);
        let medium_breakdown = medium.into_breakdown(medium_column, &mut warnings);

        let conversion_records: usize = status_breakdown
            .buckets
            .iter()
            .filter(|bucket| bucket.is_conversion)
            .map(|bucket| bucket.count)
            .sum();

        let conversion_rate = if status_breakdown.column.is_some() && total_records > 0 {
            Some(conversion_records as f64 / total_records as f64 * 100.0)
        } else {
            None
        };

        if status_breakdown.column.is_some()
            && total_records > 0
            && !status_breakdown
                .buckets
                .iter()
                .any(|bucket| bucket.is_conversion)
        {
            warnings.push(
                "Ninguna categoría de estatus está marcada como venta; la tasa de venta será 0 %."
                    .into(),
            );
        }
        if total_records == 0 {
            warnings.push("No hay registros incluidos para analizar.".into());
        }

        let status_available = mapping.status.is_some();
        let responsible_available = mapping.responsible.is_some();
        let product_available = mapping.product.is_some();
        let source_available = mapping.source.is_some();
        let medium_available = mapping.medium.is_some();
        let priority_available = mapping.priority.is_some();

        let product_template = build_product_template(&product_groups);

        let records_by_responsible = if responsible_available {
            Some(build_records_by_responsible(&responsible_groups))
        } else {
            None
        };
        let conversions_by_responsible = if status_available && responsible_available {
            Some(build_responsible_counts(&responsible_groups))
        } else {
            None
        };
        let conversions_by_product = if status_available && product_available {
            Some(build_product_counts(&product_groups))
        } else {
            None
        };
        let conversions_by_source = if status_available && source_available {
            Some(build_dimension_conversion_counts(
                &source_breakdown.buckets,
                &source_conversions,
            ))
        } else {
            None
        };
        let conversions_by_medium = if status_available && medium_available {
            Some(build_dimension_conversion_counts(
                &medium_breakdown.buckets,
                &medium_conversions,
            ))
        } else {
            None
        };
        let conversions_by_priority = if status_available && priority_available {
            Some(build_dimension_conversion_counts(
                &priority_breakdown.buckets,
                &priority_conversions,
            ))
        } else {
            None
        };
        let status_by_responsible = if status_available && responsible_available {
            Some(build_responsible_breakdowns(
                &responsible_groups,
                &status_breakdown.buckets,
                |group| &group.status_counts,
            ))
        } else {
            None
        };
        let priority_by_responsible = if priority_available && responsible_available {
            Some(build_responsible_breakdowns(
                &responsible_groups,
                &priority_breakdown.buckets,
                |group| &group.priority_counts,
            ))
        } else {
            None
        };
        let responsible_details = if responsible_available {
            Some(build_responsible_details(
                &responsible_groups,
                &ResponsibleTemplates {
                    status: &status_breakdown.buckets,
                    priority: &priority_breakdown.buckets,
                    source: &source_breakdown.buckets,
                    medium: &medium_breakdown.buckets,
                    product: &product_template,
                    estimated_column: mapping
                        .estimated_value
                        .as_ref()
                        .map(|column| column.header.as_str()),
                    has_status: status_available,
                    has_product: product_available,
                },
            ))
        } else {
            None
        };

        let estimated_value = mapping
            .estimated_value
            .as_ref()
            .map(|column| analyze_estimated_value(rows, column, &mut warnings));

        let estimated_value_by_status = if status_available && estimated_value.is_some() {
            Some(
                status_breakdown
                    .buckets
                    .iter()
                    .filter_map(|bucket| {
                        let accumulator = estimated_by_status.get(&bucket.key)?;
                        if accumulator.total() == 0 {
                            return None;
                        }
                        Some(EstimatedValueByStatus {
                            label: bucket.label.clone(),
                            color_hex: bucket.color_hex.clone(),
                            sum: if accumulator.valid_count > 0 {
                                Some(accumulator.sum)
                            } else {
                                None
                            },
                            valid_count: accumulator.valid_count,
                            empty_count: accumulator.empty_count,
                            invalid_count: accumulator.invalid_count,
                        })
                    })
                    .collect(),
            )
        } else {
            None
        };

        let estimated_value_by_product = if product_available && estimated_value.is_some() {
            Some(
                product_template
                    .iter()
                    .filter_map(|product| {
                        let accumulator = &product_groups.get(&product.key)?.estimated_value;
                        if accumulator.total() == 0 {
                            return None;
                        }
                        Some(EstimatedValueByProduct {
                            key: product.key.clone(),
                            label: product.label.clone(),
                            color_hex: product.color_hex.clone(),
                            sum: if accumulator.valid_count > 0 {
                                Some(accumulator.sum)
                            } else {
                                None
                            },
                            valid_count: accumulator.valid_count,
                            empty_count: accumulator.empty_count,
                            invalid_count: accumulator.invalid_count,
                        })
                    })
                    .collect(),
            )
        } else {
            None
        };

        let metrics = ReportMetrics {
            total_records,
            conversion_records,
            conversion_rate,
            status: status_breakdown,
            priority: priority_breakdown,
            source: source_breakdown,
            medium: medium_breakdown,
            detected_columns: mapping.detected_columns(),
            records_by_responsible,
            conversions_by_responsible,
            conversions_by_product,
            conversions_by_source,
            conversions_by_medium,
            conversions_by_priority,
            status_by_responsible,
            priority_by_responsible,
            responsible_details,
            estimated_value,
            estimated_value_by_status,
            estimated_value_by_product,
            warnings,
        };

        metrics.validate()?;
        Ok(metrics)
    }
}

fn cell(row: &[String], index: usize) -> &str {
    row.get(index).map(String::as_str).unwrap_or("")
}

fn build_records_by_responsible(groups: &HashMap<String, ResponsibleGroup>) -> Vec<GroupCount> {
    let mut values: Vec<GroupCount> = groups
        .values()
        .map(|group| GroupCount {
            label: group.label.clone(),
            total: group.total,
            conversions: group.conversions,
        })
        .collect();

    values.sort_by(|left, right| {
        right
            .total
            .cmp(&left.total)
            .then_with(|| right.conversions.cmp(&left.conversions))
            .then_with(|| left.label.cmp(&right.label))
    });

    values
}

fn build_responsible_counts(groups: &HashMap<String, ResponsibleGroup>) -> Vec<GroupCount> {
    let mut values: Vec<GroupCount> = groups
        .values()
        .map(|group| GroupCount {
            label: group.label.clone(),
            total: group.total,
            conversions: group.conversions,
        })
        .collect();

    values.sort_by(|left, right| {
        right
            .conversions
            .cmp(&left.conversions)
            .then_with(|| right.total.cmp(&left.total))
            .then_with(|| left.label.cmp(&right.label))
    });

    values
}

fn sorted_product_groups(groups: &HashMap<String, ProductGroup>) -> Vec<&ProductGroup> {
    let mut values: Vec<&ProductGroup> = groups.values().collect();

    values.sort_by(|left, right| {
        right
            .conversions
            .cmp(&left.conversions)
            .then_with(|| right.total.cmp(&left.total))
            .then_with(|| left.label.cmp(&right.label))
    });

    values
}

fn build_product_counts(groups: &HashMap<String, ProductGroup>) -> Vec<GroupCount> {
    sorted_product_groups(groups)
        .into_iter()
        .map(|group| GroupCount {
            label: group.label.clone(),
            total: group.total,
            conversions: group.conversions,
        })
        .collect()
}

fn build_product_template(groups: &HashMap<String, ProductGroup>) -> Vec<ProductTemplate> {
    sorted_product_groups(groups)
        .into_iter()
        .enumerate()
        .map(|(index, group)| ProductTemplate {
            key: group.key.clone(),
            label: group.label.clone(),
            color_hex: PRODUCT_COLORS[index % PRODUCT_COLORS.len()].to_string(),
        })
        .collect()
}

fn responsible_bucket(
    template: &CategoryCount,
    counts: &HashMap<String, usize>,
    conversions: &HashMap<String, usize>,
) -> ResponsibleBucketCount {
    ResponsibleBucketCount {
        key: template.key.clone(),
        label: template.label.clone(),
        color_hex: template.color_hex.clone(),
        total: counts.get(&template.key).copied().unwrap_or(0),
        conversions: conversions.get(&template.key).copied().unwrap_or(0),
    }
}

fn estimated_value_from_accumulator(
    column: &str,
    accumulator: &EstimatedValueAccumulator,
) -> EstimatedValueMetrics {
    EstimatedValueMetrics {
        column: column.to_string(),
        valid_count: accumulator.valid_count,
        empty_count: accumulator.empty_count,
        invalid_count: accumulator.invalid_count,
        sum: if accumulator.valid_count > 0 {
            Some(accumulator.sum)
        } else {
            None
        },
        average: if accumulator.valid_count > 0 {
            Some(accumulator.sum / accumulator.valid_count as f64)
        } else {
            None
        },
        invalid_samples: Vec::new(),
    }
}

fn build_responsible_details(
    groups: &HashMap<String, ResponsibleGroup>,
    templates: &ResponsibleTemplates<'_>,
) -> Vec<ResponsibleDetail> {
    let mut details: Vec<ResponsibleDetail> = groups
        .values()
        .map(|group| {
            let status: Vec<ResponsibleBucketCount> = templates
                .status
                .iter()
                .map(|bucket| {
                    let total = group.status_counts.get(&bucket.key).copied().unwrap_or(0);
                    ResponsibleBucketCount {
                        key: bucket.key.clone(),
                        label: bucket.label.clone(),
                        color_hex: bucket.color_hex.clone(),
                        total,
                        conversions: if bucket.is_conversion { total } else { 0 },
                    }
                })
                .collect();

            let priority: Vec<ResponsibleBucketCount> = templates
                .priority
                .iter()
                .map(|bucket| {
                    responsible_bucket(bucket, &group.priority_counts, &group.priority_conversions)
                })
                .collect();

            let source: Vec<ResponsibleBucketCount> = templates
                .source
                .iter()
                .map(|bucket| {
                    responsible_bucket(bucket, &group.source_counts, &group.source_conversions)
                })
                .collect();

            let medium: Vec<ResponsibleBucketCount> = templates
                .medium
                .iter()
                .map(|bucket| {
                    responsible_bucket(bucket, &group.medium_counts, &group.medium_conversions)
                })
                .collect();

            let product: Vec<ResponsibleBucketCount> = templates
                .product
                .iter()
                .map(|product| ResponsibleBucketCount {
                    key: product.key.clone(),
                    label: product.label.clone(),
                    color_hex: product.color_hex.clone(),
                    total: group.product_counts.get(&product.key).copied().unwrap_or(0),
                    conversions: group
                        .product_conversions
                        .get(&product.key)
                        .copied()
                        .unwrap_or(0),
                })
                .collect();

            let estimated_value = templates
                .estimated_column
                .map(|column| estimated_value_from_accumulator(column, &group.estimated_value));

            let estimated_by_status =
                if templates.has_status && templates.estimated_column.is_some() {
                    templates
                        .status
                        .iter()
                        .filter_map(|bucket| {
                            let accumulator = group.estimated_by_status.get(&bucket.key)?;
                            if accumulator.total() == 0 {
                                return None;
                            }
                            Some(EstimatedValueByStatus {
                                label: bucket.label.clone(),
                                color_hex: bucket.color_hex.clone(),
                                sum: if accumulator.valid_count > 0 {
                                    Some(accumulator.sum)
                                } else {
                                    None
                                },
                                valid_count: accumulator.valid_count,
                                empty_count: accumulator.empty_count,
                                invalid_count: accumulator.invalid_count,
                            })
                        })
                        .collect()
                } else {
                    Vec::new()
                };

            let estimated_by_product =
                if templates.has_product && templates.estimated_column.is_some() {
                    templates
                        .product
                        .iter()
                        .filter_map(|product| {
                            let accumulator = group.estimated_by_product.get(&product.key)?;
                            if accumulator.total() == 0 {
                                return None;
                            }
                            Some(EstimatedValueByProduct {
                                key: product.key.clone(),
                                label: product.label.clone(),
                                color_hex: product.color_hex.clone(),
                                sum: if accumulator.valid_count > 0 {
                                    Some(accumulator.sum)
                                } else {
                                    None
                                },
                                valid_count: accumulator.valid_count,
                                empty_count: accumulator.empty_count,
                                invalid_count: accumulator.invalid_count,
                            })
                        })
                        .collect()
                } else {
                    Vec::new()
                };

            ResponsibleDetail {
                label: group.label.clone(),
                total: group.total,
                conversions: group.conversions,
                status,
                priority,
                source,
                medium,
                product,
                estimated_value,
                estimated_by_status,
                estimated_by_product,
            }
        })
        .collect();

    details.sort_by(|left, right| {
        right
            .total
            .cmp(&left.total)
            .then_with(|| right.conversions.cmp(&left.conversions))
            .then_with(|| left.label.cmp(&right.label))
    });

    details
}

fn build_dimension_conversion_counts(
    buckets: &[CategoryCount],
    conversions: &HashMap<String, usize>,
) -> Vec<GroupCount> {
    buckets
        .iter()
        .map(|bucket| GroupCount {
            label: bucket.label.clone(),
            total: bucket.count,
            conversions: conversions.get(&bucket.key).copied().unwrap_or(0),
        })
        .collect()
}

fn build_responsible_breakdowns<F>(
    groups: &HashMap<String, ResponsibleGroup>,
    template: &[CategoryCount],
    counts: F,
) -> Vec<GroupBreakdown>
where
    F: Fn(&ResponsibleGroup) -> &HashMap<String, usize>,
{
    let mut values: Vec<GroupBreakdown> = groups
        .values()
        .map(|group| {
            let group_counts = counts(group);
            let buckets: Vec<CategoryCount> = template
                .iter()
                .map(|bucket| CategoryCount {
                    key: bucket.key.clone(),
                    label: bucket.label.clone(),
                    color_hex: bucket.color_hex.clone(),
                    count: group_counts.get(&bucket.key).copied().unwrap_or(0),
                    is_conversion: bucket.is_conversion,
                    kind: bucket.kind,
                })
                .collect();

            GroupBreakdown {
                label: group.label.clone(),
                total: group.total,
                conversions: group.conversions,
                buckets,
            }
        })
        .collect();

    values.sort_by(|left, right| {
        right
            .total
            .cmp(&left.total)
            .then_with(|| left.label.cmp(&right.label))
    });

    values
}

fn analyze_estimated_value(
    rows: &[Vec<String>],
    column: &ColumnRef,
    warnings: &mut Vec<String>,
) -> EstimatedValueMetrics {
    let mut valid_count = 0usize;
    let mut empty_count = 0usize;
    let mut invalid_count = 0usize;
    let mut sum = 0.0f64;
    let mut invalid_samples: Vec<String> = Vec::new();

    for row in rows {
        let raw = cell(row, column.index).trim();

        if raw.is_empty() {
            empty_count += 1;
            continue;
        }

        match parse_estimated_value(raw) {
            Some(value) => {
                valid_count += 1;
                sum += value;
            }
            None => {
                invalid_count += 1;
                if invalid_samples.len() < MAX_SAMPLES {
                    invalid_samples.push(normalize_display(raw));
                }
            }
        }
    }

    if invalid_count > 0 {
        let sample_suffix = if invalid_samples.is_empty() {
            String::new()
        } else {
            format!(": {}", invalid_samples.join(", "))
        };
        warnings.push(format!(
            "{} valor(es) de «{}» no son numéricos y se omitieron del cálculo{}.",
            invalid_count, column.header, sample_suffix
        ));
    }

    if valid_count == 0 {
        warnings.push(format!(
            "No hay valores numéricos válidos en «{}».",
            column.header
        ));
    }

    EstimatedValueMetrics {
        column: column.header.clone(),
        valid_count,
        empty_count,
        invalid_count,
        sum: if valid_count > 0 { Some(sum) } else { None },
        average: if valid_count > 0 {
            Some(sum / valid_count as f64)
        } else {
            None
        },
        invalid_samples,
    }
}

/// Removes a leading or trailing ISO currency code such as `MXN` or `USD`.
fn strip_currency_code(value: &str) -> &str {
    let trimmed = value.trim();
    let upper = trimmed.to_ascii_uppercase();

    for code in ["MXN", "USD", "EUR"] {
        if upper.starts_with(code) {
            return trimmed[code.len()..].trim_start();
        }
        if upper.ends_with(code) {
            return trimmed[..trimmed.len() - code.len()].trim_end();
        }
    }

    trimmed
}

/// Parses the common monetary formats found in CRM exports.
///
/// Empty values are handled by the caller and are never converted to zero. The
/// parser accepts `$`, common currency codes, thousands separators and both
/// decimal conventions. When both separators are present, the right-most one is
/// treated as the decimal separator.
fn parse_estimated_value(input: &str) -> Option<f64> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }

    let negative = trimmed.starts_with('(') && trimmed.ends_with(')');
    let inner = if negative {
        &trimmed[1..trimmed.len() - 1]
    } else {
        trimmed
    };
    let inner = strip_currency_code(inner);

    let cleaned: String = inner
        .chars()
        .filter(|character| {
            !character.is_whitespace() && *character != '$' && *character != '\u{a0}'
        })
        .collect();
    if cleaned.is_empty() {
        return None;
    }

    let last_comma = cleaned.rfind(',');
    let last_dot = cleaned.rfind('.');

    let normalized = match (last_comma, last_dot) {
        (Some(comma), Some(dot)) => {
            if comma > dot {
                let integer: String = cleaned[..comma]
                    .chars()
                    .filter(|character| *character != '.')
                    .collect();
                let decimals = &cleaned[comma + 1..];
                format!("{integer}.{decimals}")
            } else {
                let integer: String = cleaned[..dot]
                    .chars()
                    .filter(|character| *character != ',')
                    .collect();
                let decimals = &cleaned[dot + 1..];
                format!("{integer}.{decimals}")
            }
        }
        (Some(comma), None) => {
            let decimals = cleaned.len() - comma - 1;
            let integer = &cleaned[..comma];
            let looks_like_thousands = decimals == 3
                && !integer.is_empty()
                && integer
                    .chars()
                    .all(|character| character.is_ascii_digit() || character == ',');

            if looks_like_thousands {
                cleaned.replace(',', "")
            } else {
                cleaned.replace(',', ".")
            }
        }
        (None, Some(_)) => {
            if cleaned.matches('.').count() > 1 {
                cleaned.replace('.', "")
            } else {
                cleaned
            }
        }
        (None, None) => cleaned,
    };

    let mut characters = normalized.chars();
    let first = characters.next()?;
    if !(first.is_ascii_digit() || first == '-' || first == '+') {
        return None;
    }
    if !characters.all(|character| character.is_ascii_digit() || character == '.') {
        return None;
    }
    if normalized.matches('.').count() > 1
        || normalized.ends_with('.')
        || normalized.starts_with('.')
    {
        return None;
    }

    let value = normalized.parse::<f64>().ok()?;
    if !value.is_finite() {
        return None;
    }

    Some(if negative { -value.abs() } else { value })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::models::DimensionCategory;

    fn category(
        dimension: &str,
        match_value: &str,
        display_name: &str,
        color_hex: &str,
        is_conversion: bool,
        sort_order: i32,
    ) -> DimensionCategory {
        DimensionCategory {
            id: format!("{dimension}-{match_value}"),
            dimension: dimension.into(),
            match_value: match_value.into(),
            display_name: display_name.into(),
            color_hex: color_hex.into(),
            is_conversion,
            sort_order,
            is_system_default: true,
        }
    }

    fn default_categories() -> Vec<DimensionCategory> {
        vec![
            category("status", "nuevo", "Nuevo", "#38BDF8", false, 1),
            category("status", "compra", "Compra", "#22C55E", true, 2),
            category("status", "sin estatus", "Sin estatus", "#9CA3AF", false, 3),
            category("priority", "alta", "Alta", "#EAB308", false, 1),
            category("priority", "nula", "Nula", "#111827", false, 2),
            category("source", "whatsapp", "WhatsApp", "#22C55E", false, 1),
            category("source", "organico", "Orgánico", "#FDE68A", false, 2),
            category("medium", "campana", "Campaña", "#F97316", false, 1),
            category("medium", "referido", "Referido", "#A855F7", false, 2),
        ]
    }

    fn headers() -> Vec<String> {
        vec![
            "estatus".into(),
            "prioridad".into(),
            "origen".into(),
            "medio".into(),
            "responsable".into(),
            "producto".into(),
            "valor_estimado".into(),
        ]
    }

    #[allow(clippy::too_many_arguments)]
    fn row(
        status: &str,
        priority: &str,
        source: &str,
        medium: &str,
        responsible: &str,
        product: &str,
        estimated_value: &str,
    ) -> Vec<String> {
        vec![
            status.into(),
            priority.into(),
            source.into(),
            medium.into(),
            responsible.into(),
            product.into(),
            estimated_value.into(),
        ]
    }

    fn analyze(rows: Vec<Vec<String>>) -> ReportMetrics {
        MetricsEngine::analyze(&headers(), &rows, &default_categories()).expect("metrics")
    }

    fn bucket<'a>(breakdown: &'a DimensionBreakdown, label: &str) -> &'a CategoryCount {
        breakdown
            .buckets
            .iter()
            .find(|bucket| bucket.label == label)
            .unwrap_or_else(|| panic!("missing bucket {label}"))
    }

    #[test]
    fn test_detects_columns_with_case_accents_and_underscores() {
        let headers = vec![
            " ESTATUS ".to_string(),
            "Prioridad".to_string(),
            "Origen".to_string(),
            "MEDIO".to_string(),
            "Responsable".to_string(),
            "Producto".to_string(),
            "Valor_Estimado".to_string(),
        ];

        let metrics = MetricsEngine::analyze(
            &headers,
            &[row(
                "compra", "alta", "whatsapp", "campana", "Ana", "Plan A", "100",
            )],
            &default_categories(),
        )
        .expect("metrics");

        assert_eq!(metrics.detected_columns.status.as_deref(), Some("ESTATUS"));
        assert_eq!(
            metrics.detected_columns.priority.as_deref(),
            Some("Prioridad")
        );
        assert_eq!(metrics.detected_columns.source.as_deref(), Some("Origen"));
        assert_eq!(metrics.detected_columns.medium.as_deref(), Some("MEDIO"));
        assert_eq!(
            metrics.detected_columns.responsible.as_deref(),
            Some("Responsable")
        );
        assert_eq!(
            metrics.detected_columns.product.as_deref(),
            Some("Producto")
        );
        assert_eq!(
            metrics.detected_columns.estimated_value.as_deref(),
            Some("Valor_Estimado")
        );
        assert_eq!(metrics.total_records, 1);
        assert_eq!(metrics.conversion_records, 1);
    }

    #[test]
    fn test_counts_uncatalogued_missing_and_conversion() {
        let rows = vec![
            row(
                "compra", "alta", "whatsapp", "campana", "Juan", "Plan A", "100",
            ),
            row(
                "COMPRA", "ALTA", "WhatsApp", "Campaña", "juan", "Plan A", "200",
            ),
            row("nuevo", "nula", "organico", "referido", "Ana", "Plan B", ""),
            row("", "", "", "", "", "", "N/A"),
            row(
                "compra eliminada",
                "media",
                "facebook",
                "prospeccion",
                "Luis",
                "Plan C",
                "1,234.50",
            ),
        ];

        let metrics = analyze(rows);

        assert_eq!(metrics.total_records, 5);
        assert_eq!(metrics.conversion_records, 2);
        assert_eq!(metrics.conversion_rate, Some(40.0));

        assert_eq!(bucket(&metrics.status, "Compra").count, 2);
        assert_eq!(bucket(&metrics.status, "Sin estatus").count, 1);
        assert_eq!(bucket(&metrics.status, "Sin catalogar").count, 1);
        assert_eq!(metrics.status.uncatalogued_count, 1);
        assert_eq!(metrics.status.missing_count, 1);

        assert_eq!(bucket(&metrics.priority, "Alta").count, 2);
        assert_eq!(bucket(&metrics.priority, "Nula").count, 1);
        assert_eq!(bucket(&metrics.priority, "Sin dato").count, 1);
        assert_eq!(bucket(&metrics.priority, "Sin catalogar").count, 1);

        assert_eq!(bucket(&metrics.source, "WhatsApp").count, 2);
        assert_eq!(bucket(&metrics.source, "Orgánico").count, 1);
        assert_eq!(bucket(&metrics.source, "Sin dato").count, 1);
        assert_eq!(bucket(&metrics.source, "Sin catalogar").count, 1);

        assert_eq!(bucket(&metrics.medium, "Campaña").count, 2);
        assert_eq!(bucket(&metrics.medium, "Referido").count, 1);
        assert_eq!(bucket(&metrics.medium, "Sin dato").count, 1);
        assert_eq!(bucket(&metrics.medium, "Sin catalogar").count, 1);

        assert!(
            metrics
                .warnings
                .iter()
                .any(|warning| warning.contains("no catalogados en «estatus»"))
        );
        assert!(
            metrics
                .warnings
                .iter()
                .any(|warning| warning.contains("no catalogados en «origen»"))
        );
    }

    #[test]
    fn test_accent_and_case_variants_match_active_categories() {
        let metrics = analyze(vec![row(
            "Compra", "Alta", "ORGANICO", "CAMPANA", "Ana", "Plan A", "100",
        )]);

        assert_eq!(bucket(&metrics.source, "Orgánico").count, 1);
        assert_eq!(bucket(&metrics.medium, "Campaña").count, 1);
        assert_eq!(metrics.source.uncatalogued_count, 0);
        assert_eq!(metrics.medium.uncatalogued_count, 0);
    }

    #[test]
    fn test_removed_conversion_category_is_not_conversion() {
        let categories: Vec<DimensionCategory> = default_categories()
            .into_iter()
            .filter(|category| category.match_value != "compra")
            .collect();

        let metrics = MetricsEngine::analyze(
            &headers(),
            &[row(
                "compra", "alta", "whatsapp", "campana", "Ana", "Plan A", "100",
            )],
            &categories,
        )
        .expect("metrics");

        assert_eq!(metrics.conversion_records, 0);
        assert_eq!(metrics.conversion_rate, Some(0.0));
        assert_eq!(bucket(&metrics.status, "Sin catalogar").count, 1);
    }

    #[test]
    fn test_multiple_conversion_statuses_are_summed() {
        let mut categories = default_categories();
        categories.push(category(
            "status",
            "cerrado ganado",
            "Cerrado ganado",
            "#16A34A",
            true,
            4,
        ));

        let metrics = MetricsEngine::analyze(
            &headers(),
            &[
                row(
                    "compra", "alta", "whatsapp", "campana", "Ana", "Plan A", "100",
                ),
                row(
                    "cerrado ganado",
                    "alta",
                    "whatsapp",
                    "campana",
                    "Luis",
                    "Plan B",
                    "200",
                ),
            ],
            &categories,
        )
        .expect("metrics");

        assert_eq!(metrics.conversion_records, 2);
        assert_eq!(metrics.conversion_rate, Some(100.0));
    }

    #[test]
    fn test_zero_rows_has_no_rate() {
        let metrics = analyze(Vec::new());

        assert_eq!(metrics.total_records, 0);
        assert_eq!(metrics.conversion_records, 0);
        assert_eq!(metrics.conversion_rate, None);
        assert!(
            metrics
                .warnings
                .iter()
                .any(|warning| warning.contains("No hay registros"))
        );
    }

    #[test]
    fn test_missing_status_column_omits_conversion() {
        let headers = vec!["prioridad".to_string(), "origen".to_string()];
        let rows = vec![vec!["alta".to_string(), "whatsapp".to_string()]];

        let metrics =
            MetricsEngine::analyze(&headers, &rows, &default_categories()).expect("metrics");

        assert_eq!(metrics.status.column, None);
        assert!(metrics.status.buckets.is_empty());
        assert_eq!(metrics.conversion_records, 0);
        assert_eq!(metrics.conversion_rate, None);
        assert_eq!(metrics.conversions_by_source, None);
        assert!(
            metrics
                .warnings
                .iter()
                .any(|warning| warning.contains("«estatus»"))
        );
    }

    #[test]
    fn test_cross_tabs_count_records_not_units() {
        let metrics = analyze(vec![
            row(
                "compra", "alta", "whatsapp", "campana", "Juan", "Plan A", "100",
            ),
            row(
                "nuevo", "alta", "whatsapp", "campana", "juan", "Plan A", "200",
            ),
            row(
                "compra", "nula", "organico", "referido", "Ana", "Plan B", "300",
            ),
        ]);

        let responsible = metrics
            .conversions_by_responsible
            .as_ref()
            .expect("responsible cross");
        let juan = responsible
            .iter()
            .find(|group| group.label == "Juan")
            .expect("Juan group");
        assert_eq!(juan.total, 2);
        assert_eq!(juan.conversions, 1);

        let product = metrics
            .conversions_by_product
            .as_ref()
            .expect("product cross");
        let plan_a = product
            .iter()
            .find(|group| group.label == "Plan A")
            .expect("Plan A group");
        assert_eq!(plan_a.total, 2);
        assert_eq!(plan_a.conversions, 1);

        let source = metrics
            .conversions_by_source
            .as_ref()
            .expect("source cross");
        let whatsapp = source
            .iter()
            .find(|group| group.label == "WhatsApp")
            .expect("WhatsApp group");
        assert_eq!(whatsapp.total, 2);
        assert_eq!(whatsapp.conversions, 1);

        let medium = metrics
            .conversions_by_medium
            .as_ref()
            .expect("medium cross");
        let campaign = medium
            .iter()
            .find(|group| group.label == "Campaña")
            .expect("Campaña group");
        assert_eq!(campaign.total, 2);
        assert_eq!(campaign.conversions, 1);

        let priority = metrics
            .conversions_by_priority
            .as_ref()
            .expect("priority cross");
        let high = priority
            .iter()
            .find(|group| group.label == "Alta")
            .expect("Alta group");
        assert_eq!(high.total, 2);
        assert_eq!(high.conversions, 1);

        let status_by_responsible = metrics
            .status_by_responsible
            .as_ref()
            .expect("status by responsible");
        let juan_status = status_by_responsible
            .iter()
            .find(|group| group.label == "Juan")
            .expect("Juan status group");
        assert_eq!(juan_status.total, 2);
        assert_eq!(juan_status.conversions, 1);
        assert_eq!(
            juan_status
                .buckets
                .iter()
                .map(|bucket| bucket.count)
                .sum::<usize>(),
            2
        );

        let priority_by_responsible = metrics
            .priority_by_responsible
            .as_ref()
            .expect("priority by responsible");
        let ana_priority = priority_by_responsible
            .iter()
            .find(|group| group.label == "Ana")
            .expect("Ana priority group");
        assert_eq!(ana_priority.total, 1);
        assert_eq!(ana_priority.conversions, 1);
    }

    #[test]
    fn test_priority_by_responsible_works_without_status() {
        let headers = vec!["prioridad".to_string(), "responsable".to_string()];
        let rows = vec![vec!["alta".to_string(), "Ana".to_string()]];

        let metrics =
            MetricsEngine::analyze(&headers, &rows, &default_categories()).expect("metrics");

        let groups = metrics
            .priority_by_responsible
            .as_ref()
            .expect("priority by responsible");
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].label, "Ana");
        assert_eq!(groups[0].total, 1);
        assert_eq!(groups[0].conversions, 0);
        assert_eq!(
            groups[0]
                .buckets
                .iter()
                .map(|bucket| bucket.count)
                .sum::<usize>(),
            1
        );
        assert_eq!(metrics.status_by_responsible, None);
    }

    #[test]
    fn test_missing_responsible_and_product_omit_crosses() {
        let headers = vec![
            "estatus".to_string(),
            "prioridad".to_string(),
            "origen".to_string(),
            "medio".to_string(),
        ];
        let rows = vec![vec![
            "compra".to_string(),
            "alta".to_string(),
            "whatsapp".to_string(),
            "campana".to_string(),
        ]];

        let metrics =
            MetricsEngine::analyze(&headers, &rows, &default_categories()).expect("metrics");

        assert_eq!(metrics.conversions_by_responsible, None);
        assert_eq!(metrics.conversions_by_product, None);
        assert_eq!(metrics.status_by_responsible, None);
        assert_eq!(metrics.priority_by_responsible, None);
        assert!(
            metrics
                .warnings
                .iter()
                .any(|warning| warning.contains("«responsable»"))
        );
        assert!(
            metrics
                .warnings
                .iter()
                .any(|warning| warning.contains("«producto»"))
        );
    }

    #[test]
    fn test_estimated_value_formats_and_counts() {
        let metrics = analyze(vec![
            row(
                "compra",
                "alta",
                "whatsapp",
                "campana",
                "Ana",
                "Plan A",
                "$1,234.56",
            ),
            row(
                "nuevo", "alta", "whatsapp", "campana", "Luis", "Plan B", "1.234,56",
            ),
            row(
                "nuevo", "alta", "whatsapp", "campana", "Luis", "Plan B", "1234",
            ),
            row("nuevo", "alta", "whatsapp", "campana", "Luis", "Plan B", ""),
            row(
                "nuevo", "alta", "whatsapp", "campana", "Luis", "Plan B", "N/A",
            ),
        ]);

        let estimated = metrics.estimated_value.expect("estimated value");
        assert_eq!(estimated.valid_count, 3);
        assert_eq!(estimated.empty_count, 1);
        assert_eq!(estimated.invalid_count, 1);
        assert!((estimated.sum.expect("sum") - 3703.12).abs() < 1e-9);
        assert!((estimated.average.expect("average") - 3703.12 / 3.0).abs() < 1e-9);
        assert_eq!(estimated.invalid_samples, vec!["N/A"]);
        assert!(
            metrics
                .warnings
                .iter()
                .any(|warning| warning.contains("no son numéricos"))
        );
    }

    #[test]
    fn test_estimated_value_all_empty_is_not_zero() {
        let metrics = analyze(vec![
            row("compra", "alta", "whatsapp", "campana", "Ana", "Plan A", ""),
            row(
                "nuevo", "alta", "whatsapp", "campana", "Luis", "Plan B", "   ",
            ),
        ]);

        let estimated = metrics.estimated_value.expect("estimated value");
        assert_eq!(estimated.valid_count, 0);
        assert_eq!(estimated.empty_count, 2);
        assert_eq!(estimated.invalid_count, 0);
        assert_eq!(estimated.sum, None);
        assert_eq!(estimated.average, None);
        assert!(
            metrics
                .warnings
                .iter()
                .any(|warning| warning.contains("No hay valores numéricos"))
        );
    }

    #[test]
    fn test_duplicate_normalized_categories_are_merged_with_warning() {
        let mut categories = default_categories();
        categories.push(category(
            "source",
            "orgánico",
            "Orgánico duplicado",
            "#FF0000",
            false,
            3,
        ));

        let metrics = MetricsEngine::analyze(
            &headers(),
            &[row(
                "compra", "alta", "organico", "campana", "Ana", "Plan A", "100",
            )],
            &categories,
        )
        .expect("metrics");

        let organico_buckets: Vec<&CategoryCount> = metrics
            .source
            .buckets
            .iter()
            .filter(|bucket| bucket.key == "organico")
            .collect();
        assert_eq!(organico_buckets.len(), 1);
        assert_eq!(organico_buckets[0].count, 1);
        assert!(
            metrics
                .warnings
                .iter()
                .any(|warning| warning.contains("coinciden al normalizar"))
        );
    }

    #[test]
    fn test_duplicate_headers_first_wins_with_warning() {
        let headers = vec!["estatus".to_string(), "Estatus".to_string()];
        let rows = vec![vec!["compra".to_string(), "nuevo".to_string()]];

        let metrics =
            MetricsEngine::analyze(&headers, &rows, &default_categories()).expect("metrics");

        assert_eq!(metrics.detected_columns.status.as_deref(), Some("estatus"));
        assert_eq!(bucket(&metrics.status, "Compra").count, 1);
        assert_eq!(bucket(&metrics.status, "Nuevo").count, 0);
        assert!(
            metrics
                .warnings
                .iter()
                .any(|warning| warning.contains("son equivalentes"))
        );
    }

    #[test]
    fn test_empty_status_maps_to_active_sin_estatus_category() {
        let metrics = analyze(vec![row(
            "", "alta", "whatsapp", "campana", "Ana", "Plan A", "",
        )]);

        assert_eq!(bucket(&metrics.status, "Sin estatus").count, 1);
        assert_eq!(metrics.status.missing_count, 1);
        assert_eq!(metrics.status.uncatalogued_count, 0);
        assert!(
            metrics
                .status
                .buckets
                .iter()
                .all(|bucket| bucket.kind != BucketKind::Missing)
        );
    }

    #[test]
    fn test_active_categories_with_zero_counts_are_kept_in_order() {
        let metrics = analyze(vec![row(
            "compra", "alta", "whatsapp", "campana", "Ana", "Plan A", "100",
        )]);

        let labels: Vec<&str> = metrics
            .status
            .buckets
            .iter()
            .map(|bucket| bucket.label.as_str())
            .collect();
        assert_eq!(labels, vec!["Nuevo", "Compra", "Sin estatus"]);

        assert_eq!(bucket(&metrics.status, "Nuevo").count, 0);
    }

    #[test]
    fn test_reconciliation_detects_mismatch() {
        let mut metrics = analyze(vec![row(
            "compra", "alta", "whatsapp", "campana", "Ana", "Plan A", "100",
        )]);
        metrics.total_records += 1;

        let error = metrics.validate().expect_err("mismatch should fail");
        assert!(error.contains("No se pudieron reconciliar"));
    }

    #[test]
    fn test_parse_estimated_value_common_formats() {
        assert_eq!(parse_estimated_value("1234"), Some(1234.0));
        assert_eq!(parse_estimated_value("$1,234.56"), Some(1234.56));
        assert_eq!(parse_estimated_value("1.234,56"), Some(1234.56));
        assert_eq!(parse_estimated_value("1,234"), Some(1234.0));
        assert_eq!(parse_estimated_value("12,50"), Some(12.5));
        assert_eq!(parse_estimated_value("(1,234.56)"), Some(-1234.56));
        assert_eq!(parse_estimated_value(" 1 234,56 "), Some(1234.56));
        assert_eq!(parse_estimated_value("MXN 1,234.56"), Some(1234.56));
        assert_eq!(parse_estimated_value("1,234.56 USD"), Some(1234.56));
        assert_eq!(parse_estimated_value("(1.234,56 EUR)"), Some(-1234.56));
        assert_eq!(parse_estimated_value(""), None);
        assert_eq!(parse_estimated_value("N/A"), None);
    }

    #[test]
    fn test_records_by_responsible_is_independent_from_status() {
        let headers = vec!["responsable".to_string(), "prioridad".to_string()];
        let rows = vec![
            vec!["Ana".to_string(), "alta".to_string()],
            vec!["Luis".to_string(), "baja".to_string()],
            vec!["ana".to_string(), "media".to_string()],
        ];

        let metrics =
            MetricsEngine::analyze(&headers, &rows, &default_categories()).expect("metrics");

        let groups = metrics
            .records_by_responsible
            .as_ref()
            .expect("records by responsible");
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].label, "Ana");
        assert_eq!(groups[0].total, 2);
        assert_eq!(groups[0].conversions, 0);
        assert_eq!(metrics.conversions_by_responsible, None);
        assert_eq!(metrics.status_by_responsible, None);
    }

    #[test]
    fn test_records_by_responsible_sums_to_total_records() {
        let metrics = analyze(vec![
            row(
                "compra", "alta", "whatsapp", "campana", "Ana", "Plan A", "100",
            ),
            row(
                "nuevo", "alta", "whatsapp", "campana", "Luis", "Plan B", "200",
            ),
            row("compra", "nula", "web", "referido", "Ana", "Plan C", "300"),
        ]);

        let groups = metrics
            .records_by_responsible
            .as_ref()
            .expect("records by responsible");
        assert_eq!(
            groups.iter().map(|group| group.total).sum::<usize>(),
            metrics.total_records
        );
        assert_eq!(
            groups.iter().map(|group| group.conversions).sum::<usize>(),
            metrics.conversion_records
        );
        assert_eq!(groups[0].label, "Ana");
        assert_eq!(groups[0].total, 2);
    }

    #[test]
    fn test_responsible_details_reconcile_every_dimension() {
        let metrics = analyze(vec![
            row(
                "compra", "alta", "whatsapp", "campana", "Ana", "Plan A", "100",
            ),
            row(
                "nuevo", "media", "facebook", "referido", "Ana", "Plan B", "200",
            ),
            row("compra", "nula", "web", "referido", "Luis", "Plan B", "300"),
            row("", "", "sitio nuevo", "", "Luis", "", "no numérico"),
        ]);

        let details = metrics
            .responsible_details
            .as_ref()
            .expect("responsible details");
        assert_eq!(details.len(), 2);

        let ana = details
            .iter()
            .find(|detail| detail.label == "Ana")
            .expect("Ana detail");
        assert_eq!(ana.total, 2);
        assert_eq!(ana.conversions, 1);
        assert_eq!(
            ana.status
                .iter()
                .find(|bucket| bucket.label == "Compra")
                .expect("Compra bucket")
                .total,
            1
        );
        assert_eq!(
            ana.priority
                .iter()
                .find(|bucket| bucket.label == "Alta")
                .expect("Alta bucket")
                .total,
            1
        );
        assert_eq!(
            ana.product
                .iter()
                .find(|bucket| bucket.label == "Plan A")
                .expect("Plan A bucket")
                .total,
            1
        );
        assert_eq!(
            ana.source
                .iter()
                .find(|bucket| bucket.label == "WhatsApp")
                .expect("WhatsApp bucket")
                .total,
            1
        );
        let estimated = ana.estimated_value.as_ref().expect("Ana estimated value");
        assert_eq!(estimated.valid_count, 2);
        assert_eq!(estimated.sum, Some(300.0));

        let luis = details
            .iter()
            .find(|detail| detail.label == "Luis")
            .expect("Luis detail");
        assert_eq!(luis.total, 2);
        assert_eq!(luis.conversions, 1);
        assert_eq!(
            luis.status
                .iter()
                .find(|bucket| bucket.label == "Sin estatus")
                .expect("Sin estatus bucket")
                .total,
            1
        );
        assert_eq!(
            luis.source
                .iter()
                .find(|bucket| bucket.label == "Sin catalogar")
                .expect("uncatalogued bucket")
                .total,
            2
        );
        let luis_estimated = luis.estimated_value.as_ref().expect("Luis estimated value");
        assert_eq!(luis_estimated.valid_count, 1);
        assert_eq!(luis_estimated.invalid_count, 1);

        for detail in details {
            assert_eq!(
                detail
                    .status
                    .iter()
                    .map(|bucket| bucket.total)
                    .sum::<usize>(),
                detail.total
            );
            assert_eq!(
                detail
                    .priority
                    .iter()
                    .map(|bucket| bucket.total)
                    .sum::<usize>(),
                detail.total
            );
            assert_eq!(
                detail
                    .source
                    .iter()
                    .map(|bucket| bucket.total)
                    .sum::<usize>(),
                detail.total
            );
            assert_eq!(
                detail
                    .product
                    .iter()
                    .map(|bucket| bucket.total)
                    .sum::<usize>(),
                detail.total
            );
        }

        assert_eq!(
            details.iter().map(|detail| detail.total).sum::<usize>(),
            metrics.total_records
        );
        assert_eq!(
            details
                .iter()
                .map(|detail| detail.conversions)
                .sum::<usize>(),
            metrics.conversion_records
        );
    }

    #[test]
    fn test_responsible_details_omitted_without_responsible_column() {
        let headers = vec!["estatus".to_string(), "producto".to_string()];
        let rows = vec![vec!["compra".to_string(), "Plan A".to_string()]];
        let metrics =
            MetricsEngine::analyze(&headers, &rows, &default_categories()).expect("metrics");

        assert_eq!(metrics.responsible_details, None);
        assert_eq!(metrics.records_by_responsible, None);
    }

    #[test]
    fn test_estimated_value_by_status_reconciles_and_skips_empty_statuses() {
        let metrics = analyze(vec![
            row(
                "compra",
                "alta",
                "whatsapp",
                "campana",
                "Ana",
                "Plan A",
                "$1,234.56",
            ),
            row(
                "compra", "alta", "whatsapp", "campana", "Luis", "Plan B", "   ",
            ),
            row(
                "nuevo", "alta", "whatsapp", "campana", "Luis", "Plan B", "N/A",
            ),
            row(
                "nuevo", "alta", "whatsapp", "campana", "Luis", "Plan B", "500",
            ),
        ]);

        let groups = metrics
            .estimated_value_by_status
            .as_ref()
            .expect("estimated value by status");
        let compra = groups
            .iter()
            .find(|group| group.label == "Compra")
            .expect("Compra group");
        assert_eq!(compra.valid_count, 1);
        assert_eq!(compra.empty_count, 1);
        assert_eq!(compra.invalid_count, 0);
        assert!((compra.sum.expect("compra sum") - 1234.56).abs() < 1e-9);

        let nuevo = groups
            .iter()
            .find(|group| group.label == "Nuevo")
            .expect("Nuevo group");
        assert_eq!(nuevo.valid_count, 1);
        assert_eq!(nuevo.invalid_count, 1);
        assert_eq!(nuevo.sum, Some(500.0));

        let classified: usize = groups
            .iter()
            .map(|group| group.valid_count + group.empty_count + group.invalid_count)
            .sum();
        assert_eq!(classified, metrics.total_records);
        assert!(
            groups
                .iter()
                .all(|group| group.label != "Sin estatus" && group.label != "Sin catalogar")
        );
    }

    #[test]
    fn test_estimated_value_by_product_includes_missing_product_and_reconciles() {
        let metrics = analyze(vec![
            row(
                "compra", "alta", "whatsapp", "campana", "Ana", "Plan A", "100",
            ),
            row("nuevo", "alta", "whatsapp", "campana", "Luis", "", "250"),
            row(
                "nuevo", "alta", "whatsapp", "campana", "Luis", "Plan B", "N/A",
            ),
            row("nuevo", "alta", "whatsapp", "campana", "Luis", "Plan B", ""),
        ]);

        let groups = metrics
            .estimated_value_by_product
            .as_ref()
            .expect("estimated value by product");
        let plan_a = groups
            .iter()
            .find(|group| group.label == "Plan A")
            .expect("Plan A group");
        assert_eq!(plan_a.valid_count, 1);
        assert_eq!(plan_a.sum, Some(100.0));

        let missing = groups
            .iter()
            .find(|group| group.label == "Sin producto")
            .expect("missing product group");
        assert_eq!(missing.valid_count, 1);
        assert_eq!(missing.sum, Some(250.0));

        let plan_b = groups
            .iter()
            .find(|group| group.label == "Plan B")
            .expect("Plan B group");
        assert_eq!(plan_b.valid_count, 0);
        assert_eq!(plan_b.empty_count, 1);
        assert_eq!(plan_b.invalid_count, 1);
        assert_eq!(plan_b.sum, None);

        let classified: usize = groups
            .iter()
            .map(|group| group.valid_count + group.empty_count + group.invalid_count)
            .sum();
        assert_eq!(classified, metrics.total_records);
        let product_sum: f64 = groups.iter().filter_map(|group| group.sum).sum();
        let expected = metrics
            .estimated_value
            .as_ref()
            .and_then(|value| value.sum)
            .expect("overall sum");
        assert!((product_sum - expected).abs() < 1e-9);
    }

    #[test]
    fn test_estimated_value_by_status_none_when_columns_are_missing() {
        let headers = vec!["estatus".to_string(), "responsable".to_string()];
        let rows = vec![vec!["compra".to_string(), "Ana".to_string()]];
        let metrics =
            MetricsEngine::analyze(&headers, &rows, &default_categories()).expect("metrics");

        assert_eq!(metrics.estimated_value_by_status, None);

        let headers = vec!["valor_estimado".to_string()];
        let rows = vec![vec!["100".to_string()]];
        let metrics =
            MetricsEngine::analyze(&headers, &rows, &default_categories()).expect("metrics");

        assert_eq!(metrics.estimated_value_by_status, None);
    }

    #[test]
    fn test_estimated_value_by_status_uses_category_color_and_label() {
        let metrics = analyze(vec![row(
            "compra", "alta", "whatsapp", "campana", "Ana", "Plan A", "100",
        )]);

        let groups = metrics
            .estimated_value_by_status
            .as_ref()
            .expect("estimated value by status");
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].label, "Compra");
        assert_eq!(groups[0].color_hex, "#22C55E");
        assert_eq!(groups[0].sum, Some(100.0));
    }
}
