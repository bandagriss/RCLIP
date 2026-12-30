//! Atajo global Win32 (spec 004): `RegisterHotKey` sobre el hilo actual +
//! `GetMessageW` loop. Si el atajo está ocupado se reintenta cada 5 s
//! (otro programa puede haberlo registrado antes).

use std::thread::sleep;
use std::time::Duration;

use tracing::{info, warn};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, TranslateMessage, MSG, WM_HOTKEY,
};

use crate::hotkey::{Accel, HotkeyBackend};
use crate::{PlatformError, Result};

/// VK codes para las teclas soportadas del `Accel` (letras, dígitos, F1-F12).
fn vk_for_key(key: &str) -> Option<u32> {
    let k = key.to_ascii_lowercase();
    if k.len() == 1 {
        let c = k.as_bytes()[0];
        if c.is_ascii_alphabetic() {
            return Some(c.to_ascii_uppercase() as u32); // VK_A..VK_Z = 'A'..'Z'
        }
        if c.is_ascii_digit() {
            return Some(c as u32); // VK_0..VK_9 = '0'..'9'
        }
    }
    if let Some(rest) = k.strip_prefix('f') {
        if let Ok(n) = rest.parse::<u32>() {
            if (1..=12).contains(&n) {
                return Some(0x6F + n); // VK_F1..VK_F12
            }
        }
    }
    match k.as_str() {
        "space" => Some(0x20),
        "tab" => Some(0x09),
        "enter" => Some(0x0D),
        "esc" => Some(0x1B),
        "insert" => Some(0x2D),
        "delete" => Some(0x2E),
        _ => None,
    }
}

fn modifiers(accel: Accel) -> HOT_KEY_MODIFIERS {
    let mut m = HOT_KEY_MODIFIERS(0);
    if accel.control {
        m |= MOD_CONTROL;
    }
    if accel.shift {
        m |= MOD_SHIFT;
    }
    if accel.alt {
        m |= MOD_ALT;
    }
    m
}

/// Backend de atajo global Win32.
pub struct WinHotkey;

impl HotkeyBackend for WinHotkey {
    fn run(
        self: Box<Self>,
        accel: Accel,
        on_press: Box<dyn Fn() + Send>,
        _suppress: std::sync::Arc<std::sync::atomic::AtomicBool>,
    ) -> Result<()> {
        let vk = vk_for_key(accel.key).ok_or_else(|| {
            PlatformError::new(format!("hotkey: tecla '{}' no soportada", accel.key))
        })?;
        let mods = modifiers(accel);
        const HOTKEY_ID: i32 = 0x7252; // "rR" — id arbitrario del hilo

        // Si el atajo está ocupado (ERROR_HOTKEY_ALREADY_REGISTERED=1409)
        // reintentar cada 5 s; tras ~5 min se rinde y el daemon degrada
        // (popup por comando `rclip` / bandeja — spec Q2=B).
        const MAX_RETRIES: u32 = 60;
        for attempt in 0..=MAX_RETRIES {
            match unsafe { RegisterHotKey(None, HOTKEY_ID, mods, vk) } {
                Ok(()) => {
                    info!("hotkey registrado: {accel:?}");
                    break;
                }
                Err(e) if attempt < MAX_RETRIES => {
                    warn!(
                        "RegisterHotKey falló ({e}); reintento {}/{} en 5 s",
                        attempt + 1,
                        MAX_RETRIES
                    );
                    sleep(Duration::from_secs(5));
                }
                Err(e) => {
                    return Err(PlatformError::new(format!(
                        "RegisterHotKey: atajo ocupado tras {MAX_RETRIES} reintentos ({e})"
                    )));
                }
            }
        }

        // Bucle de mensajes del hilo: WM_HOTKEY llega a la cola del hilo.
        let mut msg = MSG::default();
        loop {
            let r = unsafe { GetMessageW(&mut msg, None, 0, 0) };
            match r.0 {
                0 => break, // WM_QUIT
                -1 => return Err(PlatformError::new("GetMessageW failed")),
                _ => {
                    if msg.message == WM_HOTKEY {
                        on_press();
                    } else {
                        unsafe {
                            let _ = TranslateMessage(&msg);
                            DispatchMessageW(&msg);
                        }
                    }
                }
            }
        }
        Ok(())
    }
}
