use std::io::Read as _;
use std::time::Duration;

use semver::Version;
use serde::Deserialize;
use zed_reqwest::blocking::{Client, Response};
use zzclawterm_core::NativeUpdateInfo;
use zzclawterm_core::updater::{
    RELEASES_URL, STABLE_MANIFEST_URL, UpdateChannel, UpdateManifest, parse_current_version,
    version_manifest_url,
};

const UPDATE_TIMEOUT: Duration = Duration::from_secs(20);
const USER_AGENT: &str = concat!("zzclawterm-app/", env!("CARGO_PKG_VERSION"));
const RELEASES_API: &str = "https://api.github.com/repos/jackfahdin/ZzClawTerm/releases";

fn allowed_redirect(url: &zed_reqwest::Url) -> bool {
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && (url
            .as_str()
            .starts_with(&format!("{RELEASES_URL}/download/"))
            || matches!(
                url.host_str(),
                Some(
                    "release-assets.githubusercontent.com"
                        | "objects.githubusercontent.com"
                        | "github-releases.githubusercontent.com"
                )
            ))
}

pub(crate) fn github_client(timeout: Duration) -> Result<Client, zed_reqwest::Error> {
    Client::builder()
        .connect_timeout(UPDATE_TIMEOUT)
        .timeout(timeout)
        .user_agent(USER_AGENT)
        .redirect(zed_reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() < 5 && allowed_redirect(attempt.url()) {
                attempt.follow()
            } else {
                attempt.error("unexpected GitHub release redirect")
            }
        }))
        .build()
}

/// Only retry before consuming a response. Never retry validation failures or
/// follow a redirect by replaying a temporary GitHub asset URL.
pub(crate) fn get(
    client: &Client,
    url: &str,
    check_cancel: &impl Fn() -> Result<(), String>,
) -> Result<Response, String> {
    let mut delays = [250, 500].into_iter();
    loop {
        check_cancel()?;
        let failure = match client.get(url).send() {
            Ok(response) if response.status() == zed_reqwest::StatusCode::OK => {
                return Ok(response);
            }
            Ok(response) => {
                let status = response.status();
                let message = format!("update endpoint returned {status}");
                if !matches!(status.as_u16(), 408 | 500 | 502 | 503 | 504)
                    || response.headers().contains_key("retry-after")
                {
                    return Err(message);
                }
                message
            }
            Err(error) => {
                let temporary = error.is_connect() || error.is_timeout();
                let message = format!("update request failed: {}", error.without_url());
                if !temporary {
                    return Err(message);
                }
                message
            }
        };
        let Some(delay) = delays.next() else {
            return Err(failure);
        };
        std::thread::sleep(Duration::from_millis(delay));
    }
}

fn fetch(
    client: &Client,
    url: &str,
    limit: u64,
    check_cancel: &impl Fn() -> Result<(), String>,
) -> Result<String, String> {
    let response = get(client, url, check_cancel)?;
    let mut body = String::new();
    response
        .take(limit + 1)
        .read_to_string(&mut body)
        .map_err(|error| format!("read update response failed: {error}"))?;
    if body.len() as u64 > limit {
        return Err("update response is too large".to_string());
    }
    Ok(body)
}

pub(crate) fn fetch_manifest(
    client: &Client,
    url: &str,
    check_cancel: &impl Fn() -> Result<(), String>,
) -> Result<String, String> {
    fetch(client, url, 1024 * 1024, check_cancel)
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
}

fn latest_preview(releases: &[Release]) -> Option<Version> {
    releases
        .iter()
        .filter(|r| !r.draft && r.prerelease && r.assets.iter().any(|a| a.name == "latest.json"))
        .filter_map(|r| Version::parse(r.tag_name.strip_prefix('v')?).ok())
        .filter(|v| !v.pre.is_empty())
        .max()
}

fn preview_version(client: &Client) -> Result<Version, String> {
    // GitHub's latest alias excludes prereleases. Only use the API to discover
    // a version; never use an API-provided download URL as an update source.
    for page in 1..=5 {
        let url = format!("{RELEASES_API}?per_page=30&page={page}");
        let body = fetch(client, &url, 8 * 1024 * 1024, &|| Ok(()))?;
        let releases: Vec<Release> = serde_json::from_str(&body).map_err(|e| e.to_string())?;
        if let Some(version) = latest_preview(&releases) {
            return Ok(version);
        }
        if releases.len() < 30 {
            break;
        }
    }
    Err("no published preview with latest.json found".into())
}

pub fn check_native_update() -> Result<NativeUpdateInfo, String> {
    let current = parse_current_version(env!("CARGO_PKG_VERSION")).map_err(|e| e.to_string())?;
    let client = github_client(UPDATE_TIMEOUT).map_err(|e| e.to_string())?;
    let manifest = match UpdateChannel::for_version(&current) {
        UpdateChannel::Stable => {
            UpdateManifest::parse(&fetch_manifest(&client, STABLE_MANIFEST_URL, &|| Ok(()))?)
        }
        UpdateChannel::Preview => {
            let version = preview_version(&client)?;
            UpdateManifest::parse_for_version(
                &fetch_manifest(&client, &version_manifest_url(&version), &|| Ok(()))?,
                &version,
            )
        }
    }
    .map_err(|e| e.to_string())?;
    Ok(manifest.update_info(&current))
}

#[cfg(test)]
mod tests {
    use super::{Release, allowed_redirect, latest_preview};

    #[test]
    fn retries_a_temporary_failure_but_rejects_a_partial_response() {
        use std::io::{BufRead, BufReader, Write};
        use std::net::TcpListener;
        use std::time::Duration;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/latest.json", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            for status in ["503 Service Unavailable", "200 OK", "206 Partial Content"] {
                let (mut stream, _) = listener.accept().unwrap();
                for line in BufReader::new(&stream).lines() {
                    if line.unwrap().is_empty() {
                        break;
                    }
                }
                write!(
                    stream,
                    "HTTP/1.1 {status}\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{{}}"
                )
                .unwrap();
            }
        });
        let client = zed_reqwest::blocking::Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(3))
            .build()
            .unwrap();
        assert_eq!(
            super::fetch_manifest(&client, &url, &|| Ok(())).unwrap(),
            "{}"
        );
        let error = super::fetch_manifest(&client, &url, &|| Ok(())).unwrap_err();
        assert!(error.contains("206"));
        server.join().unwrap();
    }
    use zed_reqwest::Url;

    #[test]
    fn preview_discovery_requires_a_published_version_tag_and_manifest() {
        let releases: Vec<Release> = serde_json::from_str(r#"[
            {"tag_name":"v0.3.0-beta.2","draft":false,"prerelease":true,"assets":[{"name":"latest.json"}]},
            {"tag_name":"v0.3.0-beta.10","draft":false,"prerelease":true,"assets":[{"name":"latest.json"}]},
            {"tag_name":"v0.4.0-beta.1","draft":true,"prerelease":true,"assets":[{"name":"latest.json"}]},
            {"tag_name":"v0.5.0","draft":false,"prerelease":false,"assets":[{"name":"latest.json"}]},
            {"tag_name":"v0.6.0-rc.1","draft":false,"prerelease":true,"assets":[]},
            {"tag_name":"continuous-build","draft":false,"prerelease":true,"assets":[{"name":"latest.json"}]}
        ]"#).unwrap();
        assert_eq!(
            latest_preview(&releases).unwrap().to_string(),
            "0.3.0-beta.10"
        );
        assert!(latest_preview(&releases[2..]).is_none());
    }

    #[test]
    fn redirects_are_limited_to_github_release_delivery() {
        for (url, allowed) in [
            (
                "https://github.com/jackfahdin/ZzClawTerm/releases/download/v0.3.0/latest.json",
                true,
            ),
            (
                "https://release-assets.githubusercontent.com/asset?token=test",
                true,
            ),
            (
                "https://github.com/other/project/releases/download/v0.3.0/latest.json",
                false,
            ),
            (
                "https://release-assets.githubusercontent.com.example.com/asset",
                false,
            ),
            ("http://objects.githubusercontent.com/asset", false),
        ] {
            assert_eq!(allowed_redirect(&Url::parse(url).unwrap()), allowed);
        }
    }
}
