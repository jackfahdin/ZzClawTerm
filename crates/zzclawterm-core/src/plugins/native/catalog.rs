//! Selection and persistent identity of independently released native components.
use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::plugins::native::{MAX_ARCHIVE_BYTES, NativeComponentId};
use crate::plugins::{ErrorCode, PluginError, PluginResult, validate_resource_path};

const RELEASES: &str = "https://github.com/jackfahdinfork/zzclawterm-plugins/releases/download";

impl NativeComponentId {
    fn channel(self) -> String {
        if self == Self::X11 {
            "x11-ipc2".into()
        } else {
            format!("native-{}", self.slug())
        }
    }

    pub fn index_url(self) -> String {
        format!("{RELEASES}/{}/index.json", self.channel())
    }
}

pub const INDEX_SCHEMA: u32 = 1;
pub const MAX_INDEX_BYTES: u64 = 4 * 1024 * 1024;

pub fn compatible(requirement: &str, host: &str) -> bool {
    match (
        semver::VersionReq::parse(requirement),
        semver::Version::parse(host),
    ) {
        (Ok(requirement), Ok(host)) => requirement.matches(&host),
        _ => false,
    }
}

pub fn valid_digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InstalledComponent {
    pub version: String,
    /// Digest of the signed manifest, independent of ZIP compression.
    pub digest: String,
}

impl InstalledComponent {
    pub fn validate(&self) -> PluginResult<()> {
        if semver::Version::parse(&self.version).is_err() || !valid_digest(&self.digest) {
            return Err(invalid());
        }
        validate_resource_path(&self.directory())
    }
    pub fn directory(&self) -> String {
        format!("{}-{}", self.version, self.digest)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeSelection {
    pub active: Option<InstalledComponent>,
    pub previous: Option<InstalledComponent>,
}

impl NativeSelection {
    pub fn validate(&self) -> PluginResult<()> {
        for installed in [&self.active, &self.previous].into_iter().flatten() {
            installed.validate()?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeRelease {
    pub component: NativeComponentId,
    pub version: String,
    pub host_version: String,
    pub ipc_version: u32,
    pub target: String,
    pub runtime: String,
    pub url: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeIndex {
    pub schema_version: u32,
    pub releases: Vec<NativeRelease>,
}

fn invalid() -> PluginError {
    PluginError::new(
        ErrorCode::InvalidManifest,
        "Invalid native component index or identity",
    )
}

impl NativeRelease {
    fn trusted_archive(&self) -> bool {
        let channel = self.component.channel();
        let slug = self.component.slug();
        let version = &self.version;
        let target = &self.target;
        let runtime = &self.runtime;
        if self.component == NativeComponentId::X11 {
            return target == "x86_64-pc-windows-msvc"
                && runtime == "windows-msvc"
                && self.url == format!("{RELEASES}/{channel}/x11-{version}-{target}.zip");
        }
        // Keep target and runtime literal file-name segments. Linux can have
        // several incompatible runtimes for the same Rust target.
        let safe = |s: &str| {
            !s.is_empty()
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
        };
        safe(target)
            && safe(runtime)
            && self.url == format!("{RELEASES}/{channel}/{slug}-{version}-{target}-{runtime}.zip")
    }
}

impl NativeIndex {
    pub fn validate(&self) -> PluginResult<()> {
        if self.schema_version != INDEX_SCHEMA || self.releases.len() > 10_000 {
            return Err(invalid());
        }
        let mut identities = BTreeSet::new();
        for release in &self.releases {
            if !release.trusted_archive()
                || release.size == 0
                || release.size > MAX_ARCHIVE_BYTES
                || !valid_digest(&release.sha256)
                || semver::Version::parse(&release.version).is_err()
                || semver::VersionReq::parse(&release.host_version).is_err()
                || !identities.insert((
                    release.component,
                    &release.version,
                    &release.target,
                    &release.runtime,
                ))
            {
                return Err(invalid());
            }
        }
        Ok(())
    }

    pub fn select(
        &self,
        component: NativeComponentId,
        host: &str,
        target: &str,
        runtime: &str,
    ) -> Option<&NativeRelease> {
        self.releases
            .iter()
            .filter_map(|release| {
                let version = semver::Version::parse(&release.version).ok()?;
                (release.component == component
                    && release.target == target
                    && release.runtime == runtime
                    && release.ipc_version == component.ipc_version()
                    && version.pre.is_empty()
                    && compatible(&release.host_version, host))
                .then_some((version, release))
            })
            .max_by(|a, b| a.0.cmp(&b.0))
            .map(|(_, release)| release)
    }
}

#[cfg(test)]
mod tests {
    use crate::plugins::native::NativeComponentId;
    use crate::plugins::native::catalog::{NativeIndex, NativeRelease};

    fn release(version: &str) -> NativeRelease {
        NativeRelease {
            component: NativeComponentId::Vnc,
            version: version.into(),
            host_version: ">=2.0.8, <3".into(),
            ipc_version: NativeComponentId::Vnc.ipc_version(),
            target: "x86_64-pc-windows-msvc".into(),
            runtime: "windows-msvc".into(),
            url: format!(
                "https://github.com/jackfahdinfork/zzclawterm-plugins/releases/download/native-vnc/vnc-{version}-x86_64-pc-windows-msvc-windows-msvc.zip"
            ),
            size: 123,
            sha256: "a".repeat(64),
        }
    }

    #[test]
    fn highest_compatible_stable_version_is_independent_of_host_version() {
        let mut incompatible = release("4.0.0");
        incompatible.ipc_version += 1;
        let index = NativeIndex {
            schema_version: 1,
            releases: vec![
                release("1.0.0"),
                release("1.2.0"),
                release("2.0.0-beta.1"),
                incompatible,
            ],
        };
        index.validate().unwrap();
        let chosen = index
            .select(
                NativeComponentId::Vnc,
                "2.1.0",
                "x86_64-pc-windows-msvc",
                "windows-msvc",
            )
            .unwrap();
        assert_eq!(chosen.version, "1.2.0");
        assert!(
            index
                .select(
                    NativeComponentId::Vnc,
                    "3.0.0",
                    &chosen.target,
                    &chosen.runtime
                )
                .is_none()
        );
        assert!(
            index
                .select(
                    NativeComponentId::Vnc,
                    "2.1.0",
                    &chosen.target,
                    "glibc-2.31"
                )
                .is_none()
        );
    }

    #[test]
    fn x11_archive_is_bound_to_its_channel_platform_and_version() {
        let mut item = release("1.1.0");
        item.component = NativeComponentId::X11;
        item.ipc_version = item.component.ipc_version();
        item.host_version = ">=0.3.0, <0.4.0".into();
        let url = format!(
            "{}/x11-ipc2/x11-1.1.0-x86_64-pc-windows-msvc.zip",
            super::RELEASES
        );
        item.url = url.clone();
        let mut index = NativeIndex {
            schema_version: 1,
            releases: vec![item],
        };
        index.validate().unwrap();
        assert!(
            index
                .select(
                    NativeComponentId::X11,
                    "0.3.0",
                    "x86_64-pc-windows-msvc",
                    "windows-msvc"
                )
                .is_some()
        );
        for bad in [
            url.replace("jackfahdinfork", "another"),
            url.replace("1.1.0", "1.1.1"),
            url.replace("x11-ipc2", "latest"),
            format!("{url}?redirect=1"),
        ] {
            index.releases[0].url = bad;
            assert!(index.validate().is_err());
        }
        index.releases[0].url = url;
        index.releases[0].component = NativeComponentId::Vnc;
        assert!(index.validate().is_err());
    }

    #[test]
    fn archives_must_match_the_component_platform_and_runtime() {
        let mut item = release("1.0.0");
        let url = item.url.clone();
        for bad in [
            url.replace("native-vnc", "native-rdp"),
            url.replace("jackfahdinfork", "other"),
            url.replace("x86_64", "aarch64"),
            url.replace("1.0.0", "1.1.0"),
            url.replace("windows-msvc.zip", "glibc-2.35.zip"),
            format!("{url}?token=1"),
        ] {
            item.url = bad;
            assert!(!item.trusted_archive());
        }
        item.runtime = "../other".into();
        item.url = url.replace("windows-msvc.zip", "../other.zip");
        assert!(!item.trusted_archive());
    }

    #[test]
    fn conflicting_identity_and_untrusted_download_origin_are_rejected() {
        let mut index = NativeIndex {
            schema_version: 1,
            releases: vec![release("1.0.0"), release("1.0.0")],
        };
        assert!(index.validate().is_err());
        index.releases.pop();
        index.releases[0].url = "https://untrusted.invalid/native/v1/package.zip".into();
        assert!(index.validate().is_err());
    }
}
