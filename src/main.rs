use std::net::SocketAddr;

use comfyui_api_proxy::{api, comfyui, config, utils};

#[tokio::main]
async fn main() {
    // Initialize tracing
    tracing_subscriber::fmt::init();

    // Load configuration
    config::Config::dotenv_load();
    let config = config::Config::new().expect("Failed to load configuration");
    config::Config::print_env_vars();
    // Create ComfyUI client
    let comfyui_client = comfyui::client::ComfyUIClient::new(config.comfyui_url.clone());
    let static_drive_poller =
        utils::static_drive_poller::StaticDrivePoller::new(config.static_drive_path.clone());

    tokio::spawn(async move {
        static_drive_poller.start_polling().await;
    });
    let app = api::routes::setup_routes(comfyui_client);

    // Run our application with safe parsing
    let host_str = config.api_host.clone();
    let port_str = config.api_port.clone();
    let ip: std::net::IpAddr = host_str.parse().unwrap_or_else(|_| {
        tracing::warn!("Invalid API_HOST '{}', falling back to 127.0.0.1", host_str);
        std::net::IpAddr::from([127, 0, 0, 1])
    });
    let port: u16 = port_str.parse().unwrap_or_else(|_| {
        tracing::warn!("Invalid API_PORT '{}', falling back to 8189", port_str);
        8189
    });
    let socket_address = SocketAddr::new(ip, port);
    tracing::info!("listening on {}", socket_address);
    axum::Server::bind(&socket_address)
        .serve(app.into_make_service())
        .await
        .unwrap();
}
