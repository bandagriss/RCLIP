//! Backends Windows (Win32/DWM): clipboard, atajo global, inyección de
//! input, windowing y bandeja. Ver `specs/004-windows-support/`.

pub mod clipboard;
pub mod hotkey;
pub mod input;
pub mod tray;
pub mod window;
