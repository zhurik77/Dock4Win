//! Read-only release notifications. No returned link or asset is used.
mod version;

use std::{
    io::Read,
    sync::Mutex,
    time::{Duration, Instant},
};

use reqwest::{StatusCode, blocking::Client, header::ACCEPT, redirect::Policy};

pub const PROJECT: &str = "https://github.com/zhurik77/Dock4Win";
pub const PAGE: &str = "https://github.com/zhurik77/Dock4Win/releases/latest";
const ENDPOINT: &str = "https://api.github.com/repos/zhurik77/Dock4Win/releases/latest";
const MAX_BYTES: u64 = 128 * 1024;
const CURRENT: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct UpdateInfo {
    version: String,
}

#[derive(serde::Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
}

type Check = Result<Option<UpdateInfo>, String>;

fn parse(status: StatusCode, response: impl Read) -> Check {
    match status {
        StatusCode::NOT_FOUND => return Ok(None),
        StatusCode::OK => (),
        _ => return Err(format!("Release check returned HTTP {}", status.as_u16())),
    }
    let mut bytes = Vec::new();
    response
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Cannot read release")?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("Release response too large".into());
    }
    let release: Release = serde_json::from_slice(&bytes).map_err(|_| "Invalid release")?;
    if release.draft || release.prerelease {
        return Ok(None);
    }
    Ok(
        version::newer(&release.tag_name, CURRENT)?.map(|version| UpdateInfo {
            version: version.to_owned(),
        }),
    )
}

fn fetch() -> Check {
    let response = Client::builder()
        .user_agent(concat!("Dock4Win/", env!("CARGO_PKG_VERSION")))
        .https_only(true)
        .redirect(Policy::none())
        .connect_timeout(Duration::from_secs(4))
        .timeout(Duration::from_secs(8))
        .build()
        .map_err(|_| "Cannot initialize release check")?
        .get(ENDPOINT)
        .header(ACCEPT, "application/vnd.github+json")
        .send()
        .map_err(|_| "Cannot contact GitHub Releases")?;
    parse(response.status(), response)
}

/// Run on a blocking worker, coalescing checks from reopened Settings windows.
pub fn latest() -> Check {
    static LAST: Mutex<Option<(Instant, Check)>> = Mutex::new(None);
    let mut last = LAST.lock().map_err(|_| "Release check unavailable")?;
    if let Some((time, result)) = &*last
        && time.elapsed() < Duration::from_secs(60)
    {
        return result.clone();
    }
    let result = fetch();
    *last = Some((Instant::now(), result.clone()));
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_release_is_normal_but_redirects_and_invalid_bodies_are_errors() {
        assert_eq!(parse(StatusCode::NOT_FOUND, &[][..]), Ok(None));
        assert!(parse(StatusCode::FOUND, &[][..]).is_err());
        assert!(parse(StatusCode::FORBIDDEN, &[][..]).is_err());
        assert!(parse(StatusCode::OK, &b"{}"[..]).is_err());
        assert!(parse(StatusCode::OK, std::io::repeat(b' ')).is_err());
    }

    #[test]
    fn ignores_urls_and_unpublished_releases() {
        let body = br#"{"tag_name":"v9.0.0","draft":false,"prerelease":false,"url":"file:///bad"}"#;
        assert_eq!(
            parse(StatusCode::OK, &body[..]),
            Ok(Some(UpdateInfo {
                version: "9.0.0".into()
            }))
        );
        for body in [
            r#"{"tag_name":"v9.0.0","draft":true,"prerelease":false}"#,
            r#"{"tag_name":"v9.0.0","draft":false,"prerelease":true}"#,
        ] {
            assert_eq!(parse(StatusCode::OK, body.as_bytes()), Ok(None));
        }
    }
}
