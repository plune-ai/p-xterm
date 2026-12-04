//! MobaXterm session import via the shared pxterm-import crate.

use std::path::Path;

#[tauri::command(rename_all = "snake_case")]
pub fn import_sessions(
    path: String,
    master_password: Option<String>,
) -> Result<serde_json::Value, String> {
    let result = pxterm_import::convert::import_mobaxterm(
        Path::new(&path),
        master_password.as_deref(),
        None,
        None,
    )
    .map_err(|e| format!("import failed: {e}"))?;
    serde_json::to_value(result).map_err(|e| format!("serialization failed: {e}"))
}
