use std::io::Read;

use minisign_verify::{PublicKey, Signature};
use zzclawterm_core::plugins::native::catalog::{MAX_INDEX_BYTES, NativeIndex, NativeRelease};
use zzclawterm_core::plugins::native::{NativeComponentId, RUNTIME, TARGET};
use zzclawterm_core::plugins::{ErrorCode, PluginError, PluginResult};

use crate::native::client;
use crate::package::io_error;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    index: String,
    signature: String,
}

pub(super) fn network_error() -> PluginError {
    PluginError::new(
        ErrorCode::NativeNetwork,
        "Cannot download native components; check the network and retry",
    )
}

fn check_status(status: reqwest::StatusCode) -> PluginResult<()> {
    if status == reqwest::StatusCode::NOT_FOUND {
        return Err(PluginError::new(
            ErrorCode::NativeCatalogUnavailable,
            "Native component releases are not published yet; retry later or import an official signed package",
        ));
    }
    if !status.is_success() {
        return Err(network_error());
    }
    Ok(())
}

fn download(
    url: &str,
    limit: u64,
    cancel: &impl Fn() -> PluginResult<()>,
) -> PluginResult<Vec<u8>> {
    cancel()?;
    let mut response = client()?.get(url).send().map_err(|_| network_error())?;
    check_status(response.status())?;
    if response.content_length().is_some_and(|size| size > limit) {
        return Err(io_error());
    }
    let mut bytes = Vec::new();
    let mut buffer = [0; 16384];
    loop {
        cancel()?;
        let count = response.read(&mut buffer).map_err(|_| network_error())?;
        if count == 0 {
            return Ok(bytes);
        }
        if bytes.len() as u64 + count as u64 > limit {
            return Err(io_error());
        }
        bytes.extend_from_slice(&buffer[..count]);
    }
}

pub(super) fn select(
    id: NativeComponentId,
    cancel: &impl Fn() -> PluginResult<()>,
) -> PluginResult<NativeRelease> {
    // Components are installed in the user registry, independently of ownership
    // of the application executable (including distribution-managed installs).
    // One object binds index bytes and signature, avoiding a two-object publish race.
    let bytes = download(&id.index_url(), MAX_INDEX_BYTES, cancel)?;
    let envelope: Envelope = serde_json::from_slice(&bytes).map_err(|_| io_error())?;
    let index = parse(
        envelope.index.as_bytes(),
        envelope.signature.as_bytes(),
        id.public_key(),
    )?;
    if index.releases.iter().any(|entry| entry.component != id) {
        return Err(PluginError::new(
            ErrorCode::InvalidManifest,
            "Unexpected component in release channel",
        ));
    }
    index
        .select(id, env!("CARGO_PKG_VERSION"), TARGET, RUNTIME)
        .cloned()
        .ok_or_else(|| {
            PluginError::new(
                ErrorCode::Incompatible,
                "No compatible native component release is available for this host and platform",
            )
        })
}

fn parse(bytes: &[u8], signature: &[u8], key: &str) -> PluginResult<NativeIndex> {
    let invalid = || {
        PluginError::new(
            ErrorCode::InvalidManifest,
            "Native component index signature is invalid",
        )
    };
    if bytes.len() as u64 > MAX_INDEX_BYTES || signature.len() > 8192 {
        return Err(invalid());
    }
    let signature = Signature::decode(std::str::from_utf8(signature).map_err(|_| invalid())?)
        .map_err(|_| invalid())?;
    PublicKey::from_base64(key)
        .map_err(|_| invalid())?
        .verify(bytes, &signature, false)
        .map_err(|_| invalid())?;
    let index: NativeIndex = serde_json::from_slice(bytes).map_err(|_| invalid())?;
    index.validate()?;
    Ok(index)
}

#[cfg(test)]
mod tests {
    use crate::native::catalog::{check_status, parse};
    use zzclawterm_core::plugins::ErrorCode;
    use zzclawterm_core::plugins::native::{NativeComponentId, RUNTIME, TARGET};

    #[test]
    #[ignore = "requires a signed Windows x64 X11 release directory"]
    fn signed_x11_release_round_trip() {
        check_local_release(
            "ZZCLAWTERM_X11_RELEASE",
            NativeComponentId::X11,
            "x86_64-pc-windows-msvc",
            "windows-msvc",
        );
    }

    #[test]
    #[ignore = "requires a signed release directory for this host"]
    fn signed_native_release_round_trip() {
        let component =
            std::env::var("ZZCLAWTERM_TEST_NATIVE_COMPONENT").unwrap_or_else(|_| "vnc".into());
        let id = NativeComponentId::ALL
            .into_iter()
            .find(|id| id.slug() == component)
            .unwrap();
        check_local_release("ZZCLAWTERM_NATIVE_RELEASE", id, TARGET, RUNTIME);
    }

    fn check_local_release(variable: &str, id: NativeComponentId, target: &str, runtime: &str) {
        use sha2::{Digest, Sha256};
        use zzclawterm_core::test_support::TestTempDir;
        let source =
            std::path::PathBuf::from(std::env::var_os(variable).expect("release directory"));
        let envelope: super::Envelope =
            serde_json::from_slice(&std::fs::read(source.join("index.json")).unwrap()).unwrap();
        let other = if id == NativeComponentId::X11 {
            NativeComponentId::Vnc
        } else {
            NativeComponentId::X11
        };
        let index = parse(
            envelope.index.as_bytes(),
            envelope.signature.as_bytes(),
            id.public_key(),
        )
        .unwrap();
        assert!(
            parse(
                envelope.index.as_bytes(),
                envelope.signature.as_bytes(),
                other.public_key()
            )
            .is_err()
        );
        let host = env!("CARGO_PKG_VERSION");
        let selected = index.select(id, host, target, runtime).unwrap();
        // A release directory contains the new matrix, not historical ZIPs.
        for release in index
            .releases
            .iter()
            .filter(|r| r.component == id && r.version == selected.version)
        {
            let choice = index
                .select(id, host, &release.target, &release.runtime)
                .unwrap();
            assert_eq!(choice.url, release.url);
            let zip = source.join(release.url.rsplit('/').next().unwrap());
            let bytes = std::fs::read(&zip).unwrap();
            assert_eq!(bytes.len() as u64, release.size);
            assert_eq!(hex::encode(Sha256::digest(bytes)), release.sha256);
            let dest = TestTempDir::new("zzclawterm-native-release");
            std::fs::create_dir_all(dest.path()).unwrap();
            let manifest = if release.target != TARGET || release.runtime != RUNTIME {
                crate::native::package::verify_foreign_release(
                    &zip,
                    dest.path(),
                    id,
                    &release.target,
                    &release.runtime,
                )
            } else {
                crate::native::package::extract(&zip, dest.path(), id, &|| Ok(())).unwrap();
                crate::native::package::verify(dest.path(), id, &|| Ok(())).unwrap()
            };
            assert_eq!(manifest.component_version, release.version);
            assert_eq!(manifest.host_version, release.host_version);
            assert_eq!(manifest.ipc_version, release.ipc_version);
        }
    }

    #[test]
    fn unpublished_catalog_is_distinct_from_network_failure() {
        assert_eq!(
            check_status(reqwest::StatusCode::NOT_FOUND)
                .unwrap_err()
                .code,
            ErrorCode::NativeCatalogUnavailable
        );
        for status in [
            reqwest::StatusCode::FORBIDDEN,
            reqwest::StatusCode::SERVICE_UNAVAILABLE,
            reqwest::StatusCode::FOUND,
        ] {
            assert_eq!(
                check_status(status).unwrap_err().code,
                ErrorCode::NativeNetwork
            );
        }
        assert!(check_status(reqwest::StatusCode::OK).is_ok());
    }

    #[test]
    fn index_authentication_precedes_release_selection() {
        let raw = include_bytes!("../../tests/fixtures/native/index.json");
        let signature = include_bytes!("../../tests/fixtures/native/index.minisig");
        let key = include_str!("../../tests/fixtures/native/public-key.txt");
        assert_eq!(parse(raw, signature, key).unwrap().releases.len(), 1);
        let mut changed = raw.to_vec();
        changed.push(b' ');
        assert!(parse(&changed, signature, key).is_err());
        assert!(parse(raw, signature, zzclawterm_core::plugins::native::PUBLIC_KEY).is_err());
    }
}
