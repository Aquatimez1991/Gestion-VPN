#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    vpn_server::run().await
}
