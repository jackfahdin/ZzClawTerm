//! Connection choices for terminal address links.

use crate::SavedConnection;
use crate::models::connection_batch::ConnectionBatchKind;
use crate::models::host_scan::saved_connection_endpoint;

/// An exact endpoint in the catalog takes precedence over a conventional
/// port assignment. Prefer the expected protocol among ties, then catalog
/// order. Compare borrowed host names without DNS or copying credentials.
pub fn matching_connection<'a>(
    catalog: &'a [SavedConnection],
    host: &str,
    port: u16,
    preferred: Option<ConnectionBatchKind>,
) -> Option<&'a SavedConnection> {
    let host = host.trim();
    let mut first = None;
    for connection in catalog {
        let Some((kind, saved_host, saved_port)) = saved_connection_endpoint(&connection.config)
        else {
            continue;
        };
        if port != saved_port || !host.eq_ignore_ascii_case(saved_host) {
            continue;
        }
        if preferred.is_none() || preferred == Some(kind) {
            return Some(connection);
        }
        first.get_or_insert(connection);
    }
    first
}

#[cfg(test)]
mod tests {
    use super::matching_connection;
    use crate::SavedConnection;
    use crate::models::connection_batch::ConnectionBatchKind;
    use serde_json::json;

    fn saved(id: &str, mut config: serde_json::Value) -> SavedConnection {
        config["id"] = json!(id);
        config["name"] = json!(id);
        serde_json::from_value(config).unwrap()
    }

    #[test]
    fn matching_respects_port_and_catalog_order_but_prefers_the_suggested_protocol() {
        let all = [
            saved(
                "files",
                json!({"type":"sftp","host":" lab.EXAMPLE ","port":22}),
            ),
            saved(
                "shell",
                json!({"type":"ssh","host":"LAB.example","port":22,"username":"user"}),
            ),
            saved(
                "other",
                json!({"type":"ssh","host":"lab.example","port":22,"username":"other"}),
            ),
        ];
        let find = |kind| matching_connection(&all, "lab.example", 22, kind).map(|c| c.id.as_str());
        assert_eq!(find(None), Some("files"));
        assert_eq!(find(Some(ConnectionBatchKind::Ssh)), Some("shell"));
        assert_eq!(find(Some(ConnectionBatchKind::Ftp)), Some("files"));
        assert!(matching_connection(&all, "lab.example", 2222, None).is_none());
        assert!(matching_connection(&all, "elsewhere.example", 22, None).is_none());
    }

    #[test]
    fn browser_matches_its_effective_endpoint_only() {
        let all = [
            saved(
                "admin",
                json!({"type":"browser","url":"https://Lab.example:8443/console"}),
            ),
            saved(
                "home",
                json!({"type":"browser","url":"https://lab.example/"}),
            ),
        ];
        let find =
            |port| matching_connection(&all, "lab.example", port, None).map(|c| c.id.as_str());
        assert_eq!(find(8443), Some("admin"));
        assert_eq!(find(443), Some("home"));
        assert_eq!(find(80), None);
    }
}
