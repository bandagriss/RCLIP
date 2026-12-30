//! Backends Wayland (ext-data-control / wlr-data-control vía wl-clipboard-rs,
//! KGlobalAccel, uinput/ydotool). Validación E2E en compositores reales
//! queda para la sesión Live USB (spec: entorno de validación).

pub mod clipboard;
pub mod hotkey;
pub mod input;
pub mod window;
