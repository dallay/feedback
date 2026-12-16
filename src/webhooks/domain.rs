use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use url::{Host, Url};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EndpointUrl(Url);

impl EndpointUrl {
    pub fn parse(value: &str) -> Option<Self> {
        let url = Url::parse(value.trim()).ok()?;
        if url.scheme() != "https"
            || url.host().is_none_or(|host| !matches!(host, Host::Domain(_)))
            || !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
            || url.port_or_known_default() != Some(443)
        {
            return None;
        }

        Some(Self(url))
    }

    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    // Baseline: `parse` rejects every URL without a host, so a parsed endpoint always has one.
    #[expect(clippy::expect_used, reason = "EndpointUrl::parse rejects URLs without a host")]
    pub fn host(&self) -> &str {
        self.0.host_str().expect("validated endpoint has a host")
    }
}

pub fn is_public_ip(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(address) => is_public_ipv4(address),
        IpAddr::V6(address) => is_public_ipv6(address),
    }
}

fn is_public_ipv4(address: Ipv4Addr) -> bool {
    let octets = address.octets();
    !address.is_unspecified()
        && !address.is_loopback()
        && !address.is_private()
        && !address.is_link_local()
        && !address.is_multicast()
        && !address.is_broadcast()
        && octets[0] != 0
        && octets[0] < 240
        && !(octets[0] == 100 && (64..=127).contains(&octets[1]))
        && !(octets[0] == 192 && octets[1] == 0 && octets[2] == 0)
        && !(octets[0] == 192 && octets[1] == 0 && octets[2] == 2)
        && !(octets[0] == 192 && octets[1] == 88 && octets[2] == 99)
        && !(octets[0] == 198 && (18..=19).contains(&octets[1]))
        && !(octets[0] == 198 && octets[1] == 51 && octets[2] == 100)
        && !(octets[0] == 203 && octets[1] == 0 && octets[2] == 113)
}

fn is_public_ipv6(address: Ipv6Addr) -> bool {
    let segments = address.segments();
    let prefix = u128::from(address) >> 125;
    prefix == 1
        && !(segments[0] == 0x2001 && segments[1] <= 0x01ff)
        && !(segments[0] == 0x2001 && segments[1] == 0x0db8)
        && segments[0] != 0x2002
        && !(segments[0] == 0x3fff && segments[1] <= 0x0fff)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoint_urls_require_https_domains_on_port_443_without_secrets_in_the_url() {
        assert!(EndpointUrl::parse("https://hooks.example.test/events").is_some());

        for value in [
            "http://hooks.example.test/events",
            "https://127.0.0.1/events",
            "https://[::1]/events",
            "https://hooks.example.test:8443/events",
            "https://user:pass@hooks.example.test/events",
            "https://hooks.example.test/events?token=secret",
            "https://hooks.example.test/events#fragment",
        ] {
            assert!(EndpointUrl::parse(value).is_none(), "accepted unsafe endpoint: {value}");
        }
    }

    #[test]
    fn public_address_policy_rejects_private_reserved_and_special_ranges() {
        for value in [
            "127.0.0.1",
            "10.0.0.1",
            "169.254.169.254",
            "100.64.0.1",
            "192.0.2.1",
            "198.18.0.1",
            "203.0.113.1",
            "224.0.0.1",
            "2001:db8::1",
            "2001:20::1",
            "2002::1",
            "3fff::",
            "3fff:fff:ffff:ffff:ffff:ffff:ffff:ffff",
            "::1",
            "fc00::1",
            "fe80::1",
        ] {
            let address = value.parse().expect("test IP address is valid");
            assert!(!is_public_ip(address), "accepted non-public address: {value}");
        }

        assert!(is_public_ip("8.8.8.8".parse().unwrap()));
        assert!(is_public_ip("2001:4860:4860::8888".parse().unwrap()));
    }
}
