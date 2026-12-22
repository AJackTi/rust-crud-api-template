//! Binary entry point: delegates to [`crud_server::run`].

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    crud_server::run().await
}
