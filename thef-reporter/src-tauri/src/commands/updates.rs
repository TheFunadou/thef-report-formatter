use crate::domain::models::UpdatePreferences;
use crate::state::AppState;
use serde::Serialize;
use tauri::{AppHandle, State};

/// Public page used when the current package cannot install updates itself.
pub const RELEASES_URL: &str =
    "https://github.com/TheFunadou/thef-report-formatter/releases/latest";

const LINUX_MANUAL_UPDATE_MESSAGE: &str = "La actualización automática solo está disponible en la versión AppImage. Descarga la nueva versión desde la página de lanzamientos.";
const DEVELOPMENT_UPDATE_MESSAGE: &str = "La instalación automática está deshabilitada en el entorno de desarrollo. Compila e instala la versión de release para probar las actualizaciones.";

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateContext {
    pub current_version: String,
    pub can_auto_install: bool,
    pub support_message: Option<String>,
    pub release_url: String,
    pub is_dev: bool,
    pub platform: String,
}

#[tauri::command]
pub fn get_update_preferences(state: State<'_, AppState>) -> Result<UpdatePreferences, String> {
    let db = state.db.lock().map_err(|error| error.to_string())?;
    db.get_update_preferences()
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn save_update_preferences(
    state: State<'_, AppState>,
    preferences: UpdatePreferences,
) -> Result<(), String> {
    let db = state.db.lock().map_err(|error| error.to_string())?;
    db.save_update_preferences(&preferences).map_err(|error| {
        format!("No se pudieron guardar las preferencias de actualización: {error}")
    })
}

#[tauri::command]
pub fn get_update_context(app: AppHandle) -> UpdateContext {
    let is_dev = cfg!(debug_assertions);
    let has_appimage = std::env::var_os("APPIMAGE").is_some();
    let (can_auto_install, support_message) =
        update_capability(std::env::consts::OS, has_appimage, is_dev);

    UpdateContext {
        current_version: app.package_info().version.to_string(),
        can_auto_install,
        support_message,
        release_url: RELEASES_URL.to_string(),
        is_dev,
        platform: std::env::consts::OS.to_string(),
    }
}

/// Opens the fixed release page. The frontend cannot pass an arbitrary URL.
#[tauri::command]
pub fn open_release_page() -> Result<(), String> {
    tauri_plugin_opener::open_url(RELEASES_URL, None::<String>)
        .map_err(|error| format!("No se pudo abrir la página de descargas: {error}"))
}

/// Resolves whether this installation can replace itself through the updater.
///
/// Linux only supports in-app updates for AppImage packages. Development
/// builds keep the check available but never install over the working copy.
fn update_capability(target_os: &str, has_appimage: bool, is_dev: bool) -> (bool, Option<String>) {
    if is_dev {
        return (false, Some(DEVELOPMENT_UPDATE_MESSAGE.to_string()));
    }

    if target_os == "linux" && !has_appimage {
        return (false, Some(LINUX_MANUAL_UPDATE_MESSAGE.to_string()));
    }

    (true, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_capability_allows_linux_appimage() {
        assert_eq!(update_capability("linux", true, false), (true, None));
    }

    #[test]
    fn update_capability_explains_linux_package_limitations() {
        let (allowed, message) = update_capability("linux", false, false);
        assert!(!allowed);
        assert!(message.expect("message").contains("AppImage"));
    }

    #[test]
    fn update_capability_allows_windows_and_macos() {
        assert_eq!(update_capability("windows", false, false), (true, None));
        assert_eq!(update_capability("macos", false, false), (true, None));
    }

    #[test]
    fn update_capability_disables_installation_in_development() {
        let (allowed, message) = update_capability("linux", true, true);
        assert!(!allowed);
        assert!(message.expect("message").contains("desarrollo"));
    }

    #[test]
    fn releases_url_points_to_the_public_release_page() {
        assert_eq!(
            RELEASES_URL,
            "https://github.com/TheFunadou/thef-report-formatter/releases/latest"
        );
    }
}
