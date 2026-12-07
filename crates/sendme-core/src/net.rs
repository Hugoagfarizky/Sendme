//! Finding the laptop's address on the local network (PRD F-02).

use std::net::{IpAddr, Ipv4Addr};

use serde::Serialize;

/// A private IPv4 address a phone on the same network can reach.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LanAddress {
    /// Adapter name as Windows shows it ("Wi-Fi", "Ethernet").
    pub adapter: String,
    pub ip: Ipv4Addr,
}

/// Private IPv4 addresses on real adapters, best first (Wi-Fi, then
/// Ethernet, then anything else). Virtual adapters (WSL, Hyper-V, VPNs, VMs)
/// are left out because a phone can never reach them.
pub fn lan_addresses() -> Vec<LanAddress> {
    let interfaces = match if_addrs::get_if_addrs() {
        Ok(list) => list,
        Err(_) => return Vec::new(),
    };
    let mut found: Vec<(u8, LanAddress)> = interfaces
        .into_iter()
        .filter_map(|iface| match iface.ip() {
            IpAddr::V4(ip) => rank(&iface.name, ip).map(|r| {
                (r, LanAddress { adapter: iface.name.clone(), ip })
            }),
            IpAddr::V6(_) => None,
        })
        .collect();
    found.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.adapter.cmp(&b.1.adapter)));
    found.dedup_by(|a, b| a.1.ip == b.1.ip);
    found.into_iter().map(|(_, addr)| addr).collect()
}

const VIRTUAL_HINTS: &[&str] = &[
    "vethernet", "wsl", "hyper-v", "virtualbox", "vmware", "vbox", "docker", "loopback",
    "bluetooth", "tailscale", "zerotier", "wireguard", "vpn", "tap-", "tun",
];

/// Lower is better; `None` means "not reachable from a phone on the LAN".
fn rank(adapter: &str, ip: Ipv4Addr) -> Option<u8> {
    if !ip.is_private() || ip.is_loopback() || ip.is_link_local() {
        return None;
    }
    let name = adapter.to_lowercase();
    if VIRTUAL_HINTS.iter().any(|hint| name.contains(hint)) {
        return None;
    }
    if name.contains("wi-fi") || name.contains("wifi") || name.contains("wlan") || name.contains("wireless") {
        Some(0)
    } else if name.contains("ethernet") || name.starts_with("eth") || name.starts_with("en") {
        Some(1)
    } else {
        Some(2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(s: &str) -> Ipv4Addr {
        s.parse().unwrap()
    }

    #[test]
    fn keeps_private_addresses_on_real_adapters() {
        assert_eq!(rank("Wi-Fi", ip("192.168.1.7")), Some(0));
        assert_eq!(rank("Ethernet", ip("10.0.0.4")), Some(1));
        assert_eq!(rank("Local Area Connection* 10", ip("192.168.137.1")), Some(2));
        assert_eq!(rank("Ethernet 2", ip("172.20.1.9")), Some(1));
    }

    #[test]
    fn drops_public_loopback_and_link_local() {
        assert_eq!(rank("Wi-Fi", ip("8.8.8.8")), None);
        assert_eq!(rank("Loopback Pseudo-Interface 1", ip("127.0.0.1")), None);
        assert_eq!(rank("Wi-Fi", ip("169.254.10.1")), None);
    }

    #[test]
    fn drops_virtual_adapters() {
        assert_eq!(rank("vEthernet (WSL)", ip("172.28.0.1")), None);
        assert_eq!(rank("VirtualBox Host-Only Network", ip("192.168.56.1")), None);
        assert_eq!(rank("Tailscale", ip("100.64.0.1")), None);
    }

    #[test]
    fn lan_addresses_never_panics() {
        let _ = lan_addresses();
    }
}
