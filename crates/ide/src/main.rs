#[tokio::main]
async fn main() {
    ide::run_stdio().await;
}
