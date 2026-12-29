//! Recognises the network path to the server, so that an upload test is only reused on the path
//! that it measured. The description stays in memory: the cache stores nothing but a salted hash.

use std::net::{IpAddr, SocketAddr, UdpSocket};

/// Describes the way to `server`: our address on it, the interface and the router. `None` when the
/// network cannot be told apart from another one that looks alike.
#[must_use]
pub fn identify(server: SocketAddr) -> Option<String> {
    let own = source_address(server)?;
    if own.is_loopback() {
        return Some("loopback".into());
    }
    let own = match own {
        IpAddr::V4(ip) => ip.to_string(),
        // The rest of an IPv6 address changes daily.
        IpAddr::V6(ip) => format!("{:x?}", &ip.segments()[..4]),
    };
    let hops = platform::hops(server.ip())?;
    Some(format!("{own}|{hops}"))
}

/// The address that the system would send from. Nothing is sent.
fn source_address(server: SocketAddr) -> Option<IpAddr> {
    let any: SocketAddr = if server.is_ipv4() {
        ([0, 0, 0, 0], 0).into()
    } else {
        (std::net::Ipv6Addr::UNSPECIFIED, 0).into()
    };
    let socket = UdpSocket::bind(any).ok()?;
    socket.connect(server).ok()?;
    Some(socket.local_addr().ok()?.ip().to_canonical())
}

#[cfg(target_os = "linux")]
mod platform {
    use std::fs::read_to_string;
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

    /// The route to the server and the default route, which differ with a split VPN.
    pub fn hops(server: IpAddr) -> Option<String> {
        describe(
            server,
            &read_to_string("/proc/net/route").ok()?,
            &read_to_string("/proc/net/ipv6_route").unwrap_or_default(),
            &read_to_string("/proc/net/arp").unwrap_or_default(),
        )
    }

    struct Hop {
        interface: String,
        router: Option<IpAddr>,
    }

    pub(super) fn describe(server: IpAddr, v4: &str, v6: &str, arp: &str) -> Option<String> {
        let (to_server, default) = match server.to_canonical() {
            IpAddr::V4(ip) => (route_v4(v4, ip), route_v4(v4, Ipv4Addr::UNSPECIFIED)),
            IpAddr::V6(ip) => (route_v6(v6, ip), route_v6(v6, Ipv6Addr::UNSPECIFIED)),
        };
        let mut known = false;
        let mut out = String::new();
        for (hop, target) in [(to_server, Some(server)), (default, None)] {
            let Some(hop) = hop else {
                out.push_str("none|");
                continue;
            };
            // Private networks reuse the same addresses. The router's own number does not repeat.
            let neighbour = hop.router.or(target);
            let id = neighbour.and_then(|ip| match ip {
                IpAddr::V4(_) => hardware_address(arp, ip, &hop.interface),
                IpAddr::V6(ip) => (ip.segments()[0] == 0xfe80).then(|| ip.to_string()),
            });
            known |= id.is_some();
            out.push_str(&format!(
                "{},{:?},{}|",
                hop.interface,
                hop.router,
                id.unwrap_or_default()
            ));
        }
        known.then_some(out)
    }

    fn hardware_address(arp: &str, ip: IpAddr, interface: &str) -> Option<String> {
        arp.lines().skip(1).find_map(|line| {
            let fields: Vec<&str> = line.split_whitespace().collect();
            let hit = fields.len() >= 6
                && fields[0].parse() == Ok(ip)
                && fields[5] == interface
                && fields[3] != "00:00:00:00:00:00";
            hit.then(|| fields[3].to_string())
        })
    }

    fn route_v4(table: &str, to: Ipv4Addr) -> Option<Hop> {
        let hex = |s: &str| u32::from_str_radix(s, 16).ok().map(u32::from_be);
        table
            .lines()
            .skip(1)
            .filter_map(|line| {
                let f: Vec<&str> = line.split_whitespace().collect();
                let (target, router, mask) = (hex(f.get(1)?)?, hex(f.get(2)?)?, hex(f.get(7)?)?);
                let metric: u32 = f.get(6)?.parse().ok()?;
                let up = u32::from_str_radix(f.get(3)?, 16).ok()? & 1 != 0;
                (up && to.to_bits() & mask == target).then(|| {
                    let router = (router != 0).then(|| Ipv4Addr::from_bits(router).into());
                    let hop = Hop {
                        interface: f[0].to_string(),
                        router,
                    };
                    (mask.count_ones(), std::cmp::Reverse(metric), hop)
                })
            })
            .max_by_key(|(prefix, metric, _)| (*prefix, *metric))
            .map(|(.., hop)| hop)
    }

    fn route_v6(table: &str, to: Ipv6Addr) -> Option<Hop> {
        let hex = |s: &str| u128::from_str_radix(s, 16).ok();
        table
            .lines()
            .filter_map(|line| {
                let f: Vec<&str> = line.split_whitespace().collect();
                let target = hex(f.first()?)?;
                let prefix = u32::from_str_radix(f.get(1)?, 16).ok()?;
                let router = hex(f.get(4)?)?;
                let metric = u32::from_str_radix(f.get(5)?, 16).ok()?;
                let flags = u32::from_str_radix(f.get(8)?, 16).ok()?;
                let interface = f.get(9)?;
                let mask = u128::MAX.checked_shl(128 - prefix).unwrap_or(0);
                // Up, and not one of the "unreachable" entries.
                let usable = flags & 1 != 0 && flags & 0x200 == 0 && *interface != "lo";
                (usable && to.to_bits() & mask == target).then(|| {
                    let hop = Hop {
                        interface: (*interface).to_string(),
                        router: (router != 0).then(|| Ipv6Addr::from_bits(router).into()),
                    };
                    (prefix, std::cmp::Reverse(metric), hop)
                })
            })
            .max_by_key(|(prefix, metric, _)| (*prefix, *metric))
            .map(|(.., hop)| hop)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        const V4: &str = "Iface\tDestination\tGateway\tFlags\tRefCnt\tUse\tMetric\tMask\tMTU\n\
            eth0\t00000000\t0101A8C0\t0003\t0\t0\t100\t00000000\t0\n\
            wlan0\t00000000\t0102A8C0\t0003\t0\t0\t600\t00000000\t0\n\
            tun0\t0000080A\t00000000\t0001\t0\t0\t50\t0000FFFF\t0\n\
            eth0\t0001A8C0\t00000000\t0001\t0\t0\t100\t00FFFFFF\t0\n";
        const ARP: &str = "IP address HW type Flags HW address Mask Device\n\
            192.168.1.1 0x1 0x2 20:7c:14:00:00:01 * eth0\n\
            192.168.2.1 0x1 0x2 20:7c:14:00:00:02 * wlan0\n\
            192.168.1.9 0x1 0x0 00:00:00:00:00:00 * eth0\n";

        fn at(ip: &str, arp: &str) -> Option<String> {
            describe(ip.parse().unwrap(), V4, "", arp)
        }

        #[test]
        fn the_best_route_and_its_router_name_the_network() {
            let far = at("203.0.113.5", ARP).expect("known");
            assert!(far.contains("eth0") && far.contains("20:7c:14:00:00:01"));
            assert!(!far.contains("wlan0"), "higher metric");
            assert_eq!(at("198.51.100.7", ARP), Some(far.clone()), "same way out");
            // The same addresses behind another router are another network.
            let elsewhere = ARP.replace("00:00:01", "00:00:99");
            assert_ne!(at("203.0.113.5", &elsewhere), Some(far));
            assert_eq!(at("203.0.113.5", ""), None, "could be any network");
        }

        #[test]
        fn a_vpn_route_makes_a_difference() {
            let inside = at("10.8.0.1", ARP).expect("known by the default route");
            assert!(inside.starts_with("tun0"));
            let without = V4.replace("tun0", "tun1");
            let moved = describe("10.8.0.1".parse().unwrap(), &without, "", ARP);
            assert_ne!(moved, Some(inside));
        }

        #[test]
        fn ipv6_routes_are_read_too() {
            let zero = "0".repeat(32);
            let router = "fe80000000000000227c14fffe000001";
            let v6 = format!(
                "{zero} 00 {zero} 00 {router} 00000064 00000001 00000000 00000003 eth0\n\
                 {zero} 00 {zero} 00 {zero} ffffffff 00000001 00000000 00200200 lo\n"
            );
            let got = describe("2001:db8::5".parse().unwrap(), V4, &v6, ARP).expect("known");
            assert!(got.contains("eth0") && got.contains("fe80::227c"), "{got}");
        }
    }
}

#[cfg(target_os = "windows")]
#[allow(unsafe_code)] // Plain calls into iphlpapi with zeroed out-parameters.
mod platform {
    use std::net::IpAddr;

    use windows_sys::Win32::NetworkManagement::IpHelper::{
        GetBestRoute2, GetIpNetEntry2, MIB_IPFORWARD_ROW2, MIB_IPNET_ROW2,
    };
    use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_INET6, SOCKADDR_INET};

    fn sockaddr(ip: IpAddr) -> SOCKADDR_INET {
        // SAFETY: SOCKADDR_INET is plain data for which all zeroes are valid.
        let mut raw: SOCKADDR_INET = unsafe { std::mem::zeroed() };
        match ip {
            IpAddr::V4(ip) => {
                raw.Ipv4.sin_family = AF_INET;
                raw.Ipv4.sin_addr.S_un.S_addr = u32::from_ne_bytes(ip.octets());
            }
            IpAddr::V6(ip) => {
                raw.Ipv6.sin6_family = AF_INET6;
                raw.Ipv6.sin6_addr.u.Byte = ip.octets();
            }
        }
        raw
    }

    /// Interface and hardware address of the next hop.
    fn hop(to: IpAddr) -> Option<(String, bool)> {
        let target = sockaddr(to);
        // SAFETY: every pointer is to a live local of the documented type, and null is allowed for
        // the interface and the source address.
        unsafe {
            let mut route: MIB_IPFORWARD_ROW2 = std::mem::zeroed();
            let mut source: SOCKADDR_INET = std::mem::zeroed();
            let status = GetBestRoute2(
                std::ptr::null(),
                0,
                std::ptr::null(),
                &target,
                0,
                &mut route,
                &mut source,
            );
            if status != 0 {
                return None;
            }
            let on_link = match route.NextHop.si_family {
                AF_INET => route.NextHop.Ipv4.sin_addr.S_un.S_addr == 0,
                _ => route.NextHop.Ipv6.sin6_addr.u.Byte == [0; 16],
            };
            let mut neighbour: MIB_IPNET_ROW2 = std::mem::zeroed();
            neighbour.Address = if on_link { target } else { route.NextHop };
            neighbour.InterfaceIndex = route.InterfaceIndex;
            neighbour.InterfaceLuid = route.InterfaceLuid;
            let known = GetIpNetEntry2(&mut neighbour) == 0 && neighbour.PhysicalAddressLength > 0;
            let length = (neighbour.PhysicalAddressLength as usize).min(32);
            let address = known.then(|| neighbour.PhysicalAddress[..length].to_vec());
            Some((format!("{},{address:x?}", route.InterfaceLuid.Value), known))
        }
    }

    pub fn hops(server: IpAddr) -> Option<String> {
        // Any public address stands for the default route.
        let outside: IpAddr = match server {
            IpAddr::V4(_) => [198, 51, 100, 1].into(),
            IpAddr::V6(_) => [0x2001, 0xdb8, 0, 0, 0, 0, 0, 1].into(),
        };
        let (to_server, known) = hop(server)?;
        let (default, default_known) = hop(outside).unwrap_or_default();
        (known || default_known).then(|| format!("{to_server}|{default}"))
    }
}

/// Android hides its routes from apps, so results last as long as the connection there.
#[cfg(not(any(target_os = "linux", target_os = "windows")))]
mod platform {
    pub fn hops(_server: std::net::IpAddr) -> Option<String> {
        None
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn loopback_is_always_the_same_network() {
        let local = |port| super::identify(([127, 0, 0, 1], port).into());
        assert_eq!(local(7474).as_deref(), Some("loopback"));
        assert_eq!(local(1), local(7474));
    }
}
