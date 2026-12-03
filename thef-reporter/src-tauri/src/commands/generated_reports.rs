use crate::commands::reports::validate_report_path;
use crate::domain::models::GeneratedReportItem;
use crate::state::AppState;
use std::path::PathBuf;
use tauri::State;

const MISSING_REFERENCE: &str =
    "Esta referencia ya no existe en la biblioteca. Actualiza la lista e inténtalo de nuevo.";

#[tauri::command]
pub fn list_generated_reports(
    state: State<'_, AppState>,
    query: Option<String>,
) -> Result<Vec<GeneratedReportItem>, String> {
    let db = state.db.lock().map_err(|error| error.to_string())?;
    db.get_generated_reports(query.as_deref())
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn delete_generated_report(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let db = state.db.lock().map_err(|error| error.to_string())?;
    db.delete_generated_report(&id)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn clean_missing_generated_reports(state: State<'_, AppState>) -> Result<usize, String> {
    let db = state.db.lock().map_err(|error| error.to_string())?;
    db.clean_missing_generated_reports()
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn clear_generated_reports(state: State<'_, AppState>) -> Result<(), String> {
    let db = state.db.lock().map_err(|error| error.to_string())?;
    db.clear_generated_reports()
        .map_err(|error| error.to_string())
}

/// Opens a CSV referenced by the local library.
///
/// The frontend only sends the library id; the backend resolves the route from
/// SQLite and validates it, so these commands cannot open arbitrary files.
#[tauri::command]
pub fn open_source_file(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let route = load_source_route(&state, &id)?;
    let target = validate_source_path(&route)?;
    tauri_plugin_opener::open_path(target.to_string_lossy().to_string(), None::<String>)
        .map_err(|error| format!("No se pudo abrir el archivo CSV: {error}"))
}

#[tauri::command]
pub fn reveal_source_file_in_folder(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let route = load_source_route(&state, &id)?;
    let target = validate_source_path(&route)?;
    tauri_plugin_opener::reveal_item_in_dir(target)
        .map_err(|error| format!("No se pudo mostrar el archivo en su carpeta: {error}"))
}

#[tauri::command]
pub fn open_generated_report(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let route = load_report_route(&state, &id)?;
    let target = validate_report_path(&route)?;
    tauri_plugin_opener::open_path(target.to_string_lossy().to_string(), None::<String>)
        .map_err(|error| format!("No se pudo abrir el reporte: {error}"))
}

#[tauri::command]
pub fn reveal_generated_report_in_folder(
    state: State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    let route = load_report_route(&state, &id)?;
    let target = validate_report_path(&route)?;
    tauri_plugin_opener::reveal_item_in_dir(target)
        .map_err(|error| format!("No se pudo mostrar el reporte en su carpeta: {error}"))
}

fn load_source_route(state: &State<'_, AppState>, id: &str) -> Result<String, String> {
    let db = state.db.lock().map_err(|error| error.to_string())?;
    db.get_source_file_by_id(id)
        .map_err(|error| error.to_string())?
        .map(|item| item.source_route)
        .ok_or_else(|| MISSING_REFERENCE.to_string())
}

fn load_report_route(state: &State<'_, AppState>, id: &str) -> Result<String, String> {
    let db = state.db.lock().map_err(|error| error.to_string())?;
    db.get_generated_report_by_id(id)
        .map_err(|error| error.to_string())?
        .map(|item| item.report_route)
        .ok_or_else(|| MISSING_REFERENCE.to_string())
}

/// Validates a CSV before handing it to the operating system.
///
/// Only absolute paths to existing `.csv` files are accepted. Kept separate
/// from the opener so the rules can be tested without a Tauri runtime.
fn validate_source_path(path: &str) -> Result<PathBuf, String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err("Selecciona el archivo que deseas abrir.".into());
    }

    let candidate = PathBuf::from(trimmed);
    if !candidate.is_absolute() {
        return Err(
            "La ruta del archivo no es válida. Vuelve a registrarlo desde la aplicación.".into(),
        );
    }

    if !candidate.exists() {
        return Err(format!(
            "El archivo «{}» ya no está disponible. Puede que se haya movido o eliminado.",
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
    if extension != "csv" {
        return Err("Solo se pueden abrir archivos CSV desde la biblioteca de fuentes.".into());
    }

    Ok(candidate)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_source_path_accepts_only_existing_csv_files() {
        let temp = tempfile::tempdir().expect("temp dir");

        let csv = temp.path().join("clientes.csv");
        std::fs::write(&csv, b"nombre,estatus\n").expect("seed csv");
        assert!(validate_source_path(csv.to_str().expect("utf8 path")).is_ok());

        let uppercase = temp.path().join("MAYUS.CSV");
        std::fs::write(&uppercase, b"nombre,estatus\n").expect("seed csv");
        assert!(validate_source_path(uppercase.to_str().expect("utf8 path")).is_ok());

        let txt = temp.path().join("notas.txt");
        std::fs::write(&txt, b"x").expect("seed txt");
        assert!(validate_source_path(txt.to_str().expect("utf8 path")).is_err());

        assert!(validate_source_path("clientes.csv").is_err());
        assert!(validate_source_path(temp.path().to_str().expect("utf8 path")).is_err());

        let missing = temp.path().join("no-existe.csv");
        let error =
            validate_source_path(missing.to_str().expect("utf8 path")).expect_err("missing source");
        assert!(error.contains("ya no está disponible"));
    }

    #[test]
    fn test_validate_source_path_rejects_blank_and_reports_actionable_copy() {
        assert!(validate_source_path("   ").is_err());

        let temp = tempfile::tempdir().expect("temp dir");
        let missing = temp.path().join("movido.csv");
        let error =
            validate_source_path(missing.to_str().expect("utf8 path")).expect_err("missing");
        assert!(error.contains("se haya movido o eliminado"));
        assert!(!missing.exists());
    }
}
