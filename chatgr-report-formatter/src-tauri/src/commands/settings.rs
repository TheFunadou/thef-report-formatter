use crate::domain::models::{AppSettings, DimensionCategory};
use crate::state::AppState;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager, State};

#[tauri::command]
pub fn get_app_settings(state: State<'_, AppState>) -> Result<AppSettings, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.get_app_settings().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn save_app_settings(state: State<'_, AppState>, settings: AppSettings) -> Result<(), String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.save_app_settings(&settings).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn complete_onboarding(
    state: State<'_, AppState>,
    settings: AppSettings,
    statuses: Vec<DimensionCategory>,
    priorities: Vec<DimensionCategory>,
    sources: Vec<DimensionCategory>,
    mediums: Vec<DimensionCategory>,
) -> Result<(), String> {
    validate_export_folder_path(&settings.default_export_path)?;
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.complete_onboarding(&settings, &statuses, &priorities, &sources, &mediums)
        .map_err(|e| format!("No se pudo guardar la configuración inicial: {e}"))
}

/// Chooses the best cross-platform Documents directory for generated reports.
///
/// Preference order is the OS Documents directory, `Documentos` / `Documents`
/// inside the user's home directory, and finally a `Documentos` fallback in temp.
pub fn resolve_export_folder(documents: Option<PathBuf>, home: Option<PathBuf>) -> PathBuf {
    documents
        .or_else(|| {
            home.map(|h| {
                let es_docs = h.join("Documentos");
                let en_docs = h.join("Documents");
                if es_docs.is_dir() {
                    es_docs
                } else if en_docs.is_dir() {
                    en_docs
                } else {
                    es_docs
                }
            })
        })
        .unwrap_or_else(|| std::env::temp_dir().join("Documentos"))
}

#[tauri::command]
pub fn get_suggested_export_folder(app: AppHandle) -> Result<String, String> {
    // `dirs` is the primary cross-platform resolver (Windows known folders,
    // macOS and XDG on Linux); Tauri's resolver covers environments where the
    // library cannot determine the user directory.
    let documents = dirs::document_dir().or_else(|| app.path().document_dir().ok());
    let home = dirs::home_dir().or_else(|| app.path().home_dir().ok());

    let folder = resolve_export_folder(documents, home);
    fs::create_dir_all(&folder).map_err(|err| {
        format!(
            "No se pudo preparar la carpeta de exportación «{}»: {}",
            folder.display(),
            err
        )
    })?;

    Ok(folder.to_string_lossy().to_string())
}

#[tauri::command]
pub fn validate_export_folder(path: String) -> Result<(), String> {
    validate_export_folder_path(&path)
}

pub fn validate_export_folder_path(path: &str) -> Result<(), String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err("Selecciona una carpeta de exportación antes de continuar.".into());
    }

    let folder = PathBuf::from(trimmed);
    if !folder.exists() {
        return Err(format!(
            "La carpeta «{}» no existe. Elígela de nuevo con el explorador del sistema.",
            trimmed
        ));
    }

    if !folder.is_dir() {
        return Err(format!(
            "La ruta «{}» es un archivo, no una carpeta. Elige un directorio.",
            trimmed
        ));
    }

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0);
    let probe = folder.join(format!(
        ".chatgr-write-test-{}-{}",
        std::process::id(),
        stamp
    ));

    match fs::write(&probe, b"ok") {
        Ok(_) => {
            let _ = fs::remove_file(&probe);
            Ok(())
        }
        Err(err) => Err(format!(
            "No se puede escribir en «{}». Revisa los permisos o elige otra carpeta. ({})",
            trimmed, err
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_export_folder_prefers_documents() {
        let folder = resolve_export_folder(
            Some(PathBuf::from("/home/ana/Documentos")),
            Some(PathBuf::from("/home/ana")),
        );
        assert_eq!(folder, PathBuf::from("/home/ana/Documentos"));
    }

    #[test]
    fn resolve_export_folder_falls_back_to_home_documents_then_temp() {
        let temp_home = tempfile::tempdir().expect("temp home");
        let en_docs = temp_home.path().join("Documents");
        std::fs::create_dir_all(&en_docs).expect("create Documents");
        assert_eq!(
            resolve_export_folder(None, Some(temp_home.path().to_path_buf())),
            en_docs
        );

        assert_eq!(
            resolve_export_folder(None, Some(PathBuf::from("/nonexistent-home-xyz"))),
            PathBuf::from("/nonexistent-home-xyz").join("Documentos")
        );
        assert_eq!(
            resolve_export_folder(None, None),
            std::env::temp_dir().join("Documentos")
        );
    }

    #[test]
    fn validate_export_folder_accepts_writable_directory() {
        let temp = tempfile::tempdir().expect("temp dir");
        let path = temp.path().to_string_lossy().to_string();
        assert!(validate_export_folder_path(&path).is_ok());
    }

    #[test]
    fn validate_export_folder_rejects_empty_missing_and_files() {
        assert!(validate_export_folder_path("   ").is_err());

        let missing = std::env::temp_dir().join("chatgr-carpeta-inexistente-xyz");
        assert!(validate_export_folder_path(&missing.to_string_lossy()).is_err());

        let temp = tempfile::NamedTempFile::new().expect("temp file");
        assert!(validate_export_folder_path(&temp.path().to_string_lossy()).is_err());
    }
}
