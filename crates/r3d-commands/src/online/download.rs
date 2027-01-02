//! Fetching a file of the online catalogue.

/// What is at `url`; `None` when it is over `limit` bytes.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn get(url: &str, limit: u64) -> Result<Option<Vec<u8>>, ureq::Error> {
    /// How long a download may take.
    const TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        // Never sent on to an unprotected address.
        .https_only(url.starts_with("https://"))
        .user_agent("Rustle3D")
        .build()
        .into();
    let mut response = agent.get(url).call()?;
    let body = response.body_mut().with_config().limit(limit + 1);
    match body.read_to_vec() {
        Ok(bytes) => Ok(Some(bytes)),
        Err(ureq::Error::BodyExceedsLimit(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

/// A browser has no download that waits: the page fetches what it needs
/// (spec 91).
#[cfg(target_arch = "wasm32")]
pub(super) fn get(_url: &str, _limit: u64) -> Result<Option<Vec<u8>>, &'static str> {
    Err("not from a web page")
}
