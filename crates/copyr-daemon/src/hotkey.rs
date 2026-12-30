use std::sync::Arc;

use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::GlobalHotKeyManager;
use tracing::{error, info};

use crate::state::DaemonState;

/// Atajo global `Ctrl+Alt+V` (FR-031 / spec.md).
/// En Linux usa X11 (global-hotkey crate). Corre un hilo dedicado que
/// drena `GlobalHotKeyEvent::receiver` y llama `request_popup`.
pub fn run(state: Arc<DaemonState>) {
    let manager = match GlobalHotKeyManager::new() {
        Ok(m) => m,
        Err(e) => {
            error!("global hotkey manager failed: {e}");
            return;
        }
    };
    let hotkey = HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyV);
    if let Err(e) = manager.register(hotkey) {
        error!("hotkey Ctrl+Alt+V register failed: {e}");
        return;
    }
    info!("global hotkey Ctrl+Alt+V registered");

    loop {
        match global_hotkey::GlobalHotKeyEvent::receiver().recv() {
            Ok(event) => {
                if event.state == global_hotkey::HotKeyState::Pressed {
                    info!("hotkey pressed -> request popup");
                    state.request_popup();
                }
            }
            Err(e) => {
                error!("hotkey event channel closed: {e}");
                return;
            }
        }
    }
}
