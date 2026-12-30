use std::path::Path;

use tracing_subscriber::prelude::*;

/// Inicializa `tracing` con logs estructurados a archivo con rotación
/// (FR-034) + stderr filtrado por `level`.
///
/// Retorna el guard del writer de archivo (debe mantenerse vivo).
pub fn init_logging(
    logs_dir: &Path,
    level: &str,
) -> Result<tracing_appender::non_blocking::WorkerGuard, String> {
    std::fs::create_dir_all(logs_dir).map_err(|e| format!("create logs dir: {e}"))?;

    let file_appender = tracing_appender::rolling::daily(logs_dir, "rclip.log");
    let (file_writer, guard) = tracing_appender::non_blocking(file_appender);

    let filter = tracing_subscriber::EnvFilter::try_new(level)
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));

    let file_layer = tracing_subscriber::fmt::layer()
        .with_writer(file_writer)
        .with_ansi(false)
        .with_filter(filter.clone());
    let stderr_layer = tracing_subscriber::fmt::layer()
        .with_writer(std::io::stderr)
        .with_filter(filter);

    tracing_subscriber::registry()
        .with(file_layer)
        .with(stderr_layer)
        .try_init()
        .map_err(|e| format!("tracing init: {e}"))?;

    Ok(guard)
}
