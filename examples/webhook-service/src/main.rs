use channelkit::{Adapter, CancellationToken, Provider};
use channelkit_webhook_service::{
    Binding, Error, Host, Result, demo,
    store::{Database, Limits},
};
use std::{net::SocketAddr, path::PathBuf, sync::Arc};
fn env(key: &'static str) -> Result<String> {
    std::env::var(key)
        .ok()
        .filter(|v| !v.is_empty())
        .ok_or(Error::Missing(key))
}
#[tokio::main(flavor = "multi_thread", worker_threads = 2)]
async fn main() {
    if let Err(error) = run().await {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
async fn run() -> Result<()> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args
        .first()
        .is_some_and(|arg| matches!(arg.as_str(), "send-demo" | "decide-demo"))
    {
        return demo::control(&args).await;
    }
    if args.as_slice() == ["demo"] {
        return demo::run(&std::env::current_exe()?).await;
    }
    if args.len() < 3
        || args[0] != "serve"
        || !matches!(args[2].as_str(), "--offline" | "--live")
        || args[3..]
            .iter()
            .any(|arg| !matches!(arg.as_str(), "--paused" | "--crash-after-send"))
    {
        eprintln!(
            "usage: channelkit-webhook-service demo | serve DIRECTORY --offline|--live [--paused] [--crash-after-send (offline only)]"
        );
        return Err(Error::Invalid);
    }
    let offline = args[2] == "--offline";
    let crash = args.iter().any(|arg| arg == "--crash-after-send");
    if crash && !offline {
        return Err(Error::Invalid);
    }
    let listen: SocketAddr = std::env::var("SERVICE_LISTEN")
        .unwrap_or_else(|_| "127.0.0.1:3000".into())
        .parse()
        .map_err(|_| Error::Invalid)?;
    if !listen.ip().is_loopback() {
        return Err(Error::Invalid);
    }
    let mut mock = None;
    let (bindings, admin) = if offline {
        let origin = match std::env::var("SERVICE_TEST_API_ORIGIN") {
            Ok(origin) => origin,
            Err(_) => {
                let server = demo::MockProvider::start().await?;
                let origin = server.origin.clone();
                mock = Some(server);
                origin
            }
        };
        (demo::bindings(&origin, crash)?, demo::ADMIN_TOKEN.into())
    } else {
        let names = env("CHANNELKIT_SERVICE_PROVIDERS")?;
        let mut bindings = vec![];
        for name in names.split(',') {
            let provider = name.parse::<Provider>()?;
            let (adapter, approver): (Arc<dyn Adapter>, String) = match provider {
                Provider::Slack => (
                    Arc::new(channelkit_slack::Slack::from_env("slack")?),
                    env("SLACK_APPROVER_ID")?,
                ),
                Provider::Whatsapp => (
                    Arc::new(channelkit_whatsapp::WhatsApp::from_env("whatsapp")?),
                    env("WHATSAPP_APPROVER_ID")?,
                ),
                _ => return Err(Error::Invalid),
            };
            bindings.push(Binding { adapter, approver });
        }
        (bindings, env("SERVICE_ADMIN_TOKEN")?)
    };
    let database = Database::open(&PathBuf::from(&args[1]), Limits::default())?;
    let host = Host::new(database, bindings, &admin)?;
    let listener = tokio::net::TcpListener::bind(listen).await?;
    let cancel = CancellationToken::new();
    let worker = if args.iter().any(|arg| arg == "--paused") {
        None
    } else {
        let host = host.clone();
        let token = cancel.clone();
        Some(tokio::spawn(async move { host.worker(token).await }))
    };
    println!("Listening http://{}", listener.local_addr()?);
    let shutdown = cancel.clone();
    axum::serve(listener, host.router())
        .with_graceful_shutdown(async move {
            let _ = tokio::signal::ctrl_c().await;
            shutdown.cancel();
        })
        .await?;
    cancel.cancel();
    if let Some(worker) = worker {
        worker.await?;
    }
    drop(mock);
    Ok(())
}
