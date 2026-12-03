use tokio::net::TcpListener;

use interviewiq_backend::{
    build_app, config::Settings, state::AppState, utils::logging::init_tracing,
};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let settings = Settings::from_env()?;
    init_tracing(&settings.app_env);

    let bind_addr = settings.bind_address();
    tracing::info!(
        app_name = %settings.app_name,
        environment = %settings.app_env,
        address = %bind_addr,
        "Starting InterviewIQ backend"
    );

    let state = AppState::init(settings).await?;

    // Periodic cleanup of expired temporary resume uploads
    let cleanup_state = state.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(6 * 3600));
        loop {
            interval.tick().await;
            if let Ok(removed) = cleanup_state.ats_service.cleanup_expired_temp_files().await {
                if removed > 0 {
                    tracing::info!(removed, "Cleaned up expired temporary resume files");
                }
            }
        }
    });

    let app = build_app(state);

    let listener = TcpListener::bind(&bind_addr).await?;
    tracing::info!(address = %bind_addr, "HTTP server listening");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    tracing::info!("InterviewIQ backend shut down cleanly");
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(err) = tokio::signal::ctrl_c().await {
            tracing::error!(error = %err, "Failed to install Ctrl+C handler");
        }
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut stream) => {
                stream.recv().await;
            }
            Err(err) => {
                tracing::error!(error = %err, "Failed to install SIGTERM handler");
            }
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }

    tracing::info!("Shutdown signal received, draining connections");
}
