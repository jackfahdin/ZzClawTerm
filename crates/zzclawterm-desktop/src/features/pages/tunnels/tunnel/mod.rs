mod editor;
mod row;
mod sections;

pub(in crate::features::pages::tunnels) use editor::{
    network_tunnel_editor_content, tunnel_editor_selector,
};
pub(super) use sections::{tunnel_section, tunnel_sections};

fn format_bind_host(address: &str) -> String {
    if address.contains(':') && !address.starts_with('[') {
        format!("[{address}]")
    } else {
        address.to_string()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn bind_hosts_are_bracketed_only_for_bare_ipv6() {
        assert_eq!(super::format_bind_host("192.168.1.10"), "192.168.1.10");
        assert_eq!(super::format_bind_host("::1"), "[::1]");
        assert_eq!(super::format_bind_host("[::1]"), "[::1]");
    }
}
