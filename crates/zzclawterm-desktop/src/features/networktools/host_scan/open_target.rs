//! Turning an open cell into a session.
//!
//! A scan mostly rediscovers devices the user already has connections for, so
//! clicking an open port first looks for the saved connection that already
//! dials that address with that connection type. Creating a second connection
//! for the same host would split later edits between two entries and duplicate
//! the list, so the prefilled editor is only the fallback.

use std::collections::HashMap;
use std::net::Ipv4Addr;

use gpui::Context;
use rust_i18n::t;
use zzclawterm_connections_gpui::models::ConnectionKindTab;
use zzclawterm_core::models::connection_batch::ConnectionBatchKind;
use zzclawterm_core::models::host_scan::saved_connection_endpoint;
use zzclawterm_core::{ConnectionType, SavedConnection};

use crate::features::ZzClawTermApp;
use crate::features::session::SavedConnectionStartOptions;

/// What one open protocol cell stands for.
#[derive(Clone)]
pub(in crate::features) struct HostScanTarget {
    pub ip: Ipv4Addr,
    /// Name the resolver reported for this address. It only seeds the suggested
    /// name in the prefilled editor; reuse is decided by address and type alone.
    pub hostname: Option<String>,
    pub kind: ConnectionBatchKind,
    pub port: u16,
}

/// Open the saved connection for this endpoint, or the prefilled editor.
///
/// The session is started without a window on purpose: this runs from the scan
/// window, and handing focus to a terminal that belongs to another window would
/// focus nothing. The scan window keeps focus and the new tab appears behind it.
pub(in crate::features) fn open_target(
    app: &mut ZzClawTermApp,
    target: &HostScanTarget,
    cx: &mut Context<ZzClawTermApp>,
) {
    if let Some(connection) = matching_saved_connection(app.connection_state.connections(), target)
    {
        let name = connection.name.clone();
        app.continue_saved_connection_start(connection, SavedConnectionStartOptions::default(), cx);
        app.shell.set_status(
            t!("networktools.hostScan.openedExisting", name = name.as_str()).to_string(),
        );
        cx.notify();
        return;
    }

    let seed = crate::models::ConnectionEditorSeed::from_endpoint(
        ConnectionKindTab::from_batch_kind(target.kind),
        &target.ip.to_string(),
        target.port,
        target.hostname.as_deref(),
    );
    app.open_connection_editor_prefilled(seed, cx);
}

/// The saved connection that already dials the scanned endpoint.
///
/// Matching looks at the connection type, the stored address and the port only.
/// Neither the connection's display name nor the name the scan resolved takes
/// part, so reuse does not depend on reverse DNS answering. The first match
/// wins, which is the least surprising choice when a catalog holds several
/// entries for one endpoint.
pub(in crate::features) fn matching_saved_connection(
    connections: &[SavedConnection],
    target: &HostScanTarget,
) -> Option<SavedConnection> {
    let endpoint = (target.kind, target.ip, target.port);
    connections
        .iter()
        .find(|connection| saved_endpoint(&connection.config) == Some(endpoint))
        .cloned()
}

/// Name of the saved connection behind every endpoint.
///
/// The cells are pure presentation and cannot read the catalog themselves, so
/// the window builds this once per repaint to decide between "open" and "new".
/// The key is the same triple [`matching_saved_connection`] compares, and the
/// first connection for an endpoint wins, so the tooltip can never promise a
/// different connection than the click opens.
pub(in crate::features) fn existing_endpoints(
    connections: &[SavedConnection],
) -> HashMap<(ConnectionBatchKind, Ipv4Addr, u16), String> {
    let mut endpoints = HashMap::new();
    for connection in connections {
        let Some(endpoint) = saved_endpoint(&connection.config) else {
            continue;
        };
        endpoints
            .entry(endpoint)
            .or_insert_with(|| connection.name.clone());
    }
    endpoints
}

/// The connection type, address and port a stored connection dials.
///
/// A connection saved with a host name has no address to compare against a
/// scan result, so it never matches and its cell keeps offering to create a
/// new connection.
fn saved_endpoint(config: &ConnectionType) -> Option<(ConnectionBatchKind, Ipv4Addr, u16)> {
    let (kind, host, port) = saved_connection_endpoint(config)?;
    Some((kind, host.parse().ok()?, port))
}

#[cfg(test)]
mod tests {
    use super::saved_endpoint;
    use crate::models::{ConnectionEditorSeed, ConnectionKindTab};
    use std::net::Ipv4Addr;
    use zzclawterm_core::ConnectionType;
    use zzclawterm_core::models::connection_batch::ConnectionBatchKind;

    fn config(json: serde_json::Value) -> ConnectionType {
        serde_json::from_value(json).expect("connection config fixture")
    }

    /// The key the scan table looks up for one scanned endpoint.
    fn scanned(
        kind: ConnectionBatchKind,
        port: u16,
    ) -> Option<(ConnectionBatchKind, Ipv4Addr, u16)> {
        Some((kind, Ipv4Addr::new(10, 0, 0, 5), port))
    }

    #[test]
    fn a_saved_connection_on_the_same_address_and_port_matches() {
        let ssh = config(serde_json::json!({
            "type": "ssh",
            "host": "10.0.0.5",
            "port": 2222,
            "username": "root",
        }));
        assert_eq!(
            saved_endpoint(&ssh),
            scanned(ConnectionBatchKind::Ssh, 2222)
        );
        // The same address on another port is a different connection.
        assert_ne!(saved_endpoint(&ssh), scanned(ConnectionBatchKind::Ssh, 22));
    }

    #[test]
    fn another_protocol_on_the_same_address_and_port_does_not_match() {
        let telnet = config(serde_json::json!({
            "type": "telnet",
            "host": "10.0.0.5",
            "port": 22,
        }));
        assert_ne!(
            saved_endpoint(&telnet),
            scanned(ConnectionBatchKind::Ssh, 22)
        );
        assert_eq!(
            saved_endpoint(&telnet),
            scanned(ConnectionBatchKind::Telnet, 22)
        );
    }

    #[test]
    fn a_connection_saved_with_a_host_name_has_no_address_to_match() {
        let ssh = config(serde_json::json!({
            "type": "ssh",
            "host": "nas.lan",
            "port": 22,
            "username": "root",
        }));
        assert_eq!(saved_endpoint(&ssh), None);
    }

    #[test]
    fn browser_urls_map_back_to_the_scanned_endpoint() {
        let browser = config(serde_json::json!({
            "type": "browser",
            "url": "https://10.0.0.5/console",
        }));
        assert_eq!(
            saved_endpoint(&browser),
            scanned(ConnectionBatchKind::Browser, 443)
        );
        assert_ne!(
            saved_endpoint(&browser),
            scanned(ConnectionBatchKind::Browser, 80)
        );

        let named = config(serde_json::json!({
            "type": "browser",
            "url": "https://nas.lan",
        }));
        assert_eq!(saved_endpoint(&named), None);
    }

    #[test]
    fn editor_uses_the_resolved_name_only_for_display() {
        let seed = ConnectionEditorSeed::from_endpoint(
            ConnectionKindTab::Ssh,
            "192.0.2.1",
            2222,
            Some("lab.example"),
        );
        assert_eq!(seed.host.as_deref(), Some("192.0.2.1"));
        assert_eq!(seed.name.as_deref(), Some("lab.example (SSH)"));
        assert_eq!(seed.port, Some(2222));
        assert_eq!(seed.url, None);
    }

    #[test]
    fn browser_editor_preserves_the_authority_and_uses_the_url_field() {
        for (port, url) in [
            (80, "http://lab.example"),
            (443, "https://lab.example"),
            (8080, "http://lab.example:8080"),
        ] {
            let seed = ConnectionEditorSeed::from_endpoint(
                ConnectionKindTab::Browser,
                "lab.example",
                port,
                None,
            );
            assert_eq!(seed.host, None);
            assert_eq!(seed.url.as_deref(), Some(url));
            assert_eq!(seed.port, Some(port));
        }
    }
}
