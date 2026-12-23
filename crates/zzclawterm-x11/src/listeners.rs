//! Local IPv4 listening endpoints. Queried off the UI thread while settings are open.

use std::net::Ipv4Addr;

#[cfg(windows)]
mod windows;

#[cfg(windows)]
pub(crate) use windows::query;

// The helper reports a verified loopback endpoint, not the child PID. A
// different process can bind the same port on another local interface.
fn server_bindings(rows: &[(Ipv4Addr, u32)]) -> Vec<Ipv4Addr> {
    let owner = rows
        .iter()
        .find(|(ip, _)| *ip == Ipv4Addr::LOCALHOST)
        .or_else(|| rows.iter().find(|(ip, _)| ip.is_unspecified()));
    let Some((_, pid)) = owner else {
        return Vec::new();
    };
    rows.iter()
        .filter_map(|(ip, owner)| (owner == pid).then_some(*ip))
        .collect()
}

fn listening_displays(
    bindings: &[Ipv4Addr],
    adapters: &[(Ipv4Addr, String)],
    display: u16,
) -> Vec<String> {
    let mut result = Vec::new();
    for binding in bindings {
        if binding.is_unspecified() {
            for (address, name) in adapters {
                result.push(format!("{address}:{display}.0 ({name})"));
            }
        } else {
            let name = adapters.iter().find(|(address, _)| address == binding);
            result.push(match name {
                Some((_, name)) => format!("{binding}:{display}.0 ({name})"),
                None => format!("{binding}:{display}.0"),
            });
        }
    }
    result.sort();
    result.dedup();
    result
}

#[cfg(test)]
mod tests {
    use super::{listening_displays, server_bindings};
    use std::net::Ipv4Addr;

    #[test]
    fn only_the_process_serving_loopback_can_advertise_bindings() {
        let lan = Ipv4Addr::new(192, 168, 1, 2);
        assert!(server_bindings(&[(lan, 2)]).is_empty());
        assert_eq!(
            server_bindings(&[(lan, 2), (Ipv4Addr::LOCALHOST, 1)]),
            [Ipv4Addr::LOCALHOST]
        );
        assert_eq!(
            server_bindings(&[(lan, 1), (Ipv4Addr::LOCALHOST, 1)]),
            [lan, Ipv4Addr::LOCALHOST]
        );
        assert_eq!(
            server_bindings(&[(Ipv4Addr::UNSPECIFIED, 1)]),
            [Ipv4Addr::UNSPECIFIED]
        );
    }

    #[test]
    fn loopback_listener_does_not_advertise_lan_interfaces() {
        let adapters = vec![
            (Ipv4Addr::LOCALHOST, "Loopback".into()),
            (Ipv4Addr::new(192, 168, 1, 2), "Ethernet".into()),
        ];
        assert_eq!(
            listening_displays(&[Ipv4Addr::LOCALHOST], &adapters, 1),
            vec!["127.0.0.1:1.0 (Loopback)"]
        );
        assert_eq!(
            listening_displays(&[Ipv4Addr::UNSPECIFIED], &adapters, 2),
            vec!["127.0.0.1:2.0 (Loopback)", "192.168.1.2:2.0 (Ethernet)"]
        );
        assert!(listening_displays(&[], &adapters, 0).is_empty());
    }
}
