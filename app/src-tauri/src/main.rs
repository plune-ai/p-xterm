mod import;
mod master;
mod sftp;
mod ssh;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tauri::{AppHandle, Manager};

pub struct AppState {
    pub sessions: Arc<Mutex<HashMap<String, Arc<pxterm_ssh::Session>>>>,
    /// Saved sessions; `Err` keeps the reason (e.g. another window holds the file).
    pub store: Mutex<Result<pxterm_store::Store, String>>,
    /// The master password key while PXterm is unlocked (never on disk).
    pub master: Mutex<Option<pxterm_secrets::MasterKey>>,
    /// Cancel flag of every running SFTP transfer, by transfer id.
    pub transfers: Arc<Mutex<HashMap<String, Arc<std::sync::atomic::AtomicBool>>>>,
}

/// Where PXterm keeps sessions.json and known_hosts. `PXTERM_CONFIG_DIR`
/// overrides it, so tests never touch the user's own files.
pub fn config_dir(app: &AppHandle) -> Result<PathBuf, String> {
    if let Some(dir) = std::env::var_os("PXTERM_CONFIG_DIR") {
        return Ok(PathBuf::from(dir));
    }
    app.path().app_config_dir().map_err(|e| e.to_string())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_fs::init())
        .setup(|app| {
            let store = config_dir(app.handle())
                .and_then(|d| pxterm_store::Store::open(d.join("sessions.json")).map_err(|e| e.to_string()));
            app.manage(AppState {
                sessions: Arc::new(Mutex::new(HashMap::new())),
                store: Mutex::new(store),
                master: Mutex::new(None),
                transfers: Arc::new(Mutex::new(HashMap::new())),
            });
            master::watch_os_lock(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            ssh::ssh_connect,
            ssh::ssh_write,
            ssh::ssh_resize,
            ssh::ssh_disconnect,
            ssh::secret_forget,
            sftp::sftp_list,
            sftp::sftp_home,
            sftp::sftp_mkdir,
            sftp::sftp_rename,
            sftp::sftp_remove,
            sftp::sftp_chmod,
            sftp::sftp_download,
            sftp::sftp_upload,
            sftp::sftp_transfer_cancel,
            import::sessions_list,
            import::sessions_import,
            import::sessions_import_putty,
            import::ssh_config_suggestions,
            import::sessions_add,
            import::session_touch,
            import::session_edit,
            import::session_duplicate,
            import::session_delete,
            import::session_restore,
            master::master_status,
            master::master_enable,
            master::master_unlock,
            master::master_lock,
            master::master_disable,
        ])
        .run(tauri::generate_context!())
        .expect("error while running PXterm");
}
