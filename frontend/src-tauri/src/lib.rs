use tauri::Manager;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use std::process::{Command, Child};
use std::sync::{Arc, Mutex};

// Shared state for the child process
struct BackendProcess(Arc<Mutex<Option<Child>>>);

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let backend_process = Arc::new(Mutex::new(None));
    let backend_process_clone = backend_process.clone();

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(move |app, _shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                         println!("Panic Quit triggered!");
                         app.exit(0);
                    }
                })
                .build(),
        )
        .manage(BackendProcess(backend_process.clone()))
        .setup(move |app| {
            // 1. Spawn Backend
            let mut root_dir = std::env::current_dir().unwrap();
            
            if root_dir.ends_with("src-tauri") {
                root_dir.pop(); 
            }
            if root_dir.ends_with("frontend") {
                 root_dir.pop();
            }
            
            let main_py = root_dir.join("backend/main.py");
            let venv_python = root_dir.join("backend/venv/bin/python");
            
            println!("Launching Backend Sidecar at {:?}", venv_python);

            if venv_python.exists() {
                 match Command::new(&venv_python)
                .arg(&main_py)
                .env("PROTOCOL_BUFFERS_PYTHON_IMPLEMENTATION", "python")
                .spawn() {
                    Ok(child) => {
                        println!("Backend spawned with PID: {}", child.id());
                        *backend_process_clone.lock().unwrap() = Some(child);
                    }
                    Err(e) => {
                        eprintln!("Failed to spawn backend: {}", e);
                    }
                }
            } else {
                eprintln!("Python venv not found");
            }

            // 2. Register Global Shortcut: Cmd+Shift+Q
            let shortcut = "Command+Shift+Q";
            app.global_shortcut().register(shortcut)?;

            // 3. macOS Hardening (Absolute Kiosk)
            #[cfg(target_os = "macos")]
            unsafe {
                use cocoa::appkit::{NSApp, NSApplication, NSApplicationPresentationOptions};
                
                let options = NSApplicationPresentationOptions::NSApplicationPresentationHideDock
                    | NSApplicationPresentationOptions::NSApplicationPresentationHideMenuBar
                    | NSApplicationPresentationOptions::NSApplicationPresentationDisableProcessSwitching
                    | NSApplicationPresentationOptions::NSApplicationPresentationDisableForceQuit
                    | NSApplicationPresentationOptions::NSApplicationPresentationDisableSessionTermination
                    | NSApplicationPresentationOptions::NSApplicationPresentationDisableAppleMenu
                    | NSApplicationPresentationOptions::NSApplicationPresentationFullScreen;
                
                let app = NSApp();
                app.setPresentationOptions_(options);
            }

            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while running tauri application")
        .run(move |app_handle, event| {
             match event {
                tauri::RunEvent::Exit => {
                     let state = app_handle.state::<BackendProcess>();
                     let process_mutex = state.0.clone();
                     let lock_result = process_mutex.lock();
                     if let Ok(mut guard) = lock_result {
                         if let Some(mut child) = guard.take() {
                             println!("Killing backend process...");
                             let _ = child.kill();
                         }
                     }
                }
                _ => {}
            }
        });
}
