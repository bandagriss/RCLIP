//! Inyección de input Win32 (spec 004): `SendInput` para Ctrl+V /
//! Ctrl+Shift+V según el exe destino (terminales), y `popup_origin()`
//! basado en la posición del cursor (Windows sí posiciona ventanas).

use tracing::{debug, warn};
use windows::Win32::Foundation::{CloseHandle, HWND, POINT};
use windows::Win32::System::Threading::{
    AttachThreadInput, GetCurrentThreadId, OpenProcess, QueryFullProcessImageNameW,
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
    VIRTUAL_KEY, VK_CONTROL, VK_SHIFT, VK_V,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetForegroundWindow, GetWindowThreadProcessId, SetForegroundWindow,
};

use crate::input::{InputInjector, PasteTarget};
use crate::{PlatformError, Result};

/// Ejecutables considerados terminal (pegar con Ctrl+Shift+V).
const TERMINAL_EXES: &[&str] = &[
    "windowsterminal",
    "cmd",
    "powershell",
    "pwsh",
    "wsl",
    "mintty",
    "alacritty",
    "wezterm",
    "kitty",
    "tabby",
    "hyper",
    "conhost",
    "git-bash",
    "bash",
];

fn exe_name(hwnd_bits: usize) -> Option<String> {
    let hwnd = HWND(hwnd_bits as *mut _);
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return None;
        }
        let proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            proc,
            PROCESS_NAME_WIN32,
            windows::core::PWSTR(buf.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(proc);
        if ok.is_err() || len == 0 {
            return None;
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        path.rsplit(['\\', '/'])
            .next()
            .map(|s| s.to_lowercase())
            .map(|s| s.trim_end_matches(".exe").to_string())
    }
}

fn classify(exe: Option<&str>) -> PasteTarget {
    match exe {
        Some(e) if TERMINAL_EXES.iter().any(|t| e.contains(t)) => PasteTarget::Terminal,
        _ => PasteTarget::Normal,
    }
}

fn key_input(vk: VIRTUAL_KEY, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: if up {
                    KEYBD_EVENT_FLAGS(KEYEVENTF_KEYUP.0)
                } else {
                    KEYBD_EVENT_FLAGS(0)
                },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn send(inputs: &[INPUT]) -> Result<()> {
    let sent = unsafe { SendInput(inputs, std::mem::size_of::<INPUT>() as i32) };
    if sent as usize != inputs.len() {
        return Err(PlatformError::new(format!(
            "SendInput envió {sent}/{} eventos",
            inputs.len()
        )));
    }
    Ok(())
}

/// Inyector Win32: Ctrl+V (o Ctrl+Shift+V en terminales).
pub struct WinInput {
    /// HWND de la ventana que tenía el foco al abrir el popup (como usize:
    /// HWND no es Send). 0 = ninguna.
    prev_hwnd: usize,
    target: PasteTarget,
}

impl WinInput {
    pub fn boxed() -> Result<Box<dyn InputInjector>> {
        Ok(Box::new(Self {
            prev_hwnd: 0,
            target: PasteTarget::Normal,
        }))
    }

    /// Devuelve el foco a la ventana guardada. Usa AttachThreadInput para
    /// saltarse la restricción de SetForegroundWindow entre procesos.
    fn restore_focus(&self) {
        if self.prev_hwnd == 0 {
            return;
        }
        let hwnd = HWND(self.prev_hwnd as *mut _);
        unsafe {
            if GetForegroundWindow() == hwnd {
                return;
            }
            let cur = GetCurrentThreadId();
            let mut tgt_pid = 0u32;
            let tgt_thread = GetWindowThreadProcessId(hwnd, Some(&mut tgt_pid));
            let attached = AttachThreadInput(cur, tgt_thread, true);
            let _ = SetForegroundWindow(hwnd);
            if attached.as_bool() {
                let _ = AttachThreadInput(cur, tgt_thread, false);
            }
            if GetForegroundWindow() != hwnd {
                debug!("SetForegroundWindow no devolvió el foco; se pega en la ventana actual");
            }
        }
    }
}

impl InputInjector for WinInput {
    fn note_popup_open(&mut self) {
        unsafe {
            self.prev_hwnd = GetForegroundWindow().0 as usize;
        }
        self.target = classify(exe_name(self.prev_hwnd).as_deref());
        debug!("popup target: {:?}", self.target);
    }

    fn paste(&mut self) -> Result<()> {
        self.restore_focus();
        let inputs = if self.target == PasteTarget::Terminal {
            vec![
                key_input(VK_CONTROL, false),
                key_input(VK_SHIFT, false),
                key_input(VK_V, false),
                key_input(VK_V, true),
                key_input(VK_SHIFT, true),
                key_input(VK_CONTROL, true),
            ]
        } else {
            vec![
                key_input(VK_CONTROL, false),
                key_input(VK_V, false),
                key_input(VK_V, true),
                key_input(VK_CONTROL, true),
            ]
        };
        match send(&inputs) {
            Ok(()) => Ok(()),
            Err(e) => {
                warn!("paste SendInput falló: {e}");
                Err(e)
            }
        }
    }

    fn popup_origin(&mut self) -> Option<(i32, i32)> {
        unsafe {
            let mut pt = POINT::default();
            if GetCursorPos(&mut pt).is_err() {
                return None;
            }
            // Esquina sup-izq del popup ~24 px bajo-derecha del cursor.
            Some((pt.x + 24, pt.y + 24))
        }
    }

    fn target(&self) -> PasteTarget {
        self.target
    }
}
