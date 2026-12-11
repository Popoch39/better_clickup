//! Serves a Gateway with the configuration of the environment (see [`gateway::Config::from_env`]),
//! on the address of `GATEWAY_LISTEN_ADDRESS`.

use std::error::Error;

use gateway::Config;
use tokio::net::TcpListener;

const LISTEN_ADDRESS_VAR: &str = "GATEWAY_LISTEN_ADDRESS";
const DEFAULT_LISTEN_ADDRESS: &str = "127.0.0.1:8920";

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    tracing_subscriber::fmt::init();
    let config = Config::from_env()?;
    let address =
        std::env::var(LISTEN_ADDRESS_VAR).unwrap_or_else(|_| DEFAULT_LISTEN_ADDRESS.to_owned());
    let listener = TcpListener::bind(&address).await?;
    let router = gateway::router(config).await?;
    tracing::info!(%address, "the Gateway is listening");
    axum::serve(listener, router).await?;
    Ok(())
}
