#![forbid(unsafe_code)]

use std::{
    io::{self, Write},
    process::ExitCode,
    sync::Arc,
};

use anyhow::Context;
use mimotion::cli::{self, CliAction};
use mimotion::scheduling::Scheduler;
use mimotion::{config::Config, state::AppState, storage::db, web};
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;
use tracing_subscriber::EnvFilter;

fn main() -> ExitCode {
    match cli::parse_args(std::env::args_os().skip(1)) {
        Ok(CliAction::Help) => {
            let _ = io::stdout().write_all(cli::help_text().as_bytes());
            return ExitCode::SUCCESS;
        }
        Ok(CliAction::Version) => {
            let _ = writeln!(io::stdout(), "{}", cli::version_text());
            return ExitCode::SUCCESS;
        }
        Err(error) => {
            let _ = writeln!(io::stderr(), "{error}");
            return ExitCode::from(2);
        }
        Ok(CliAction::Run) => {}
    }

    let result = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .context("初始化异步运行时失败")
        .and_then(|runtime| runtime.block_on(run()));

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            let _ = writeln!(io::stderr(), "Error: {error:?}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    init_tracing();

    let config = Arc::new(Config::from_env().context("配置无效")?);
    let pool = db::connect_and_migrate(&config)
        .await
        .context("初始化 SQLite 数据库失败")?;
    db::initialize_admin(&config, &pool)
        .await
        .context("初始化管理员失败")?;
    let state = Arc::new(AppState::new(config.clone(), pool).context("初始化应用状态失败")?);

    let listener = TcpListener::bind(config.web_bind_address)
        .await
        .with_context(|| format!("绑定 Web 地址 {} 失败", config.web_bind_address))?;

    tracing::info!(
        address = %config.web_bind_address,
        database = %config.database_path.display(),
        event = "web_server_started"
    );

    let stop = CancellationToken::new();
    let scheduler_task = tokio::spawn(Scheduler::new(state.clone()).run(stop.clone()));
    axum::serve(listener, web::router(state))
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("Web 服务运行失败")?;
    stop.cancel();
    let _ = scheduler_task.await;

    Ok(())
}

fn init_tracing() {
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("off,mimotion=info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .compact()
        .init();
}

async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("failed to install signal handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }

    tracing::info!(event = "service_shutdown");
}
