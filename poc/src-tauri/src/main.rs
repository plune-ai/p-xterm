mod import;
mod sftp;
mod ssh;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

pub struct AppState {
    pub sessions: Arc<Mutex<HashMap<String, Arc<pxterm_ssh::Session>>>>,
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_fs::init())
        .manage(AppState {
            sessions: Arc::new(Mutex::new(HashMap::new())),
        })
        .invoke_handler(tauri::generate_handler![
            ssh::ssh_connect,
            ssh::ssh_write,
            ssh::ssh_resize,
            ssh::ssh_disconnect,
            ssh::secret_forget,
            sftp::sftp_list,
            sftp::sftp_download,
            sftp::sftp_upload,
            import::import_sessions,
        ])
        .run(tauri::generate_context!())
        .expect("error while running PXterm POC");
}
