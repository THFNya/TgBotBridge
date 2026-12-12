fn main() {
    let mut builder = ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(15))
        .timeout_read(std::time::Duration::from_secs(30))
        .user_agent("TgBotBridge/1.0");
    if let Ok(connector) = ureq::native_tls::TlsConnector::new() {
        builder = builder.tls_connector(std::sync::Arc::new(connector));
    }
    let agent = builder.build();
    match agent
        .get("https://api.github.com/repos/Flowseal/tg-ws-proxy/releases/latest")
        .set("Accept", "application/vnd.github+json")
        .call()
    {
        Ok(resp) => {
            let status = resp.status();
            let body = resp.into_string().unwrap_or_default();
            println!("HTTP {status}, {} bytes", body.len());
        }
        Err(err) => println!("ERROR {err:?}"),
    }
}
