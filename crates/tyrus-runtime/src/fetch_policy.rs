//! The outgoing policy `fetch` enforces: which destinations a program is
//! allowed to reach.
//!
//! This exists for one attack. A route that hands `fetch` a URL the client
//! chose turns the server into the attacker's messenger: the request leaves
//! from inside the network, so it reaches what the network was protecting.
//! `http://169.254.169.254/` is the cloud metadata service, which answers
//! credentials to anyone who can reach it and treats reachability as the
//! authentication; `http://localhost:6379` is the cache that has no password
//! because only the application was supposed to speak to it.
//!
//! Two decisions shape the whole module:
//!
//! **The check is on the address, not on the name.** A name check is not a
//! check: `evil.com` is free to resolve to `169.254.169.254`, and then a
//! hostname allowlist has approved the metadata service. So the filter sits in
//! the resolver, where the addresses are known, and a URL that names an address
//! outright is checked before dispatch, because a literal never reaches a
//! resolver at all. Both gates are needed; either one alone leaves a way
//! through.
//!
//! **Nothing is blocked unless the program asked.** A program that talks to
//! `10.0.0.5` on purpose is ordinary, and a runtime that silently refused it
//! would teach its author to turn the protection off entirely. So the default
//! policy is empty, and what it costs is a resolver that answers exactly what
//! the system would.

use std::collections::HashSet;
use std::ffi::c_void;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::{Arc, RwLock};

/// The refusal a blocked destination produces.
///
/// The message says nothing about which host was refused, and that is the
/// convention every native module here follows: these two strings are static
/// text, so the error path allocates nothing, which matters because running out
/// of memory is one of the states it has to work in.
pub(crate) const BLOCKED: (&str, &str) = (
    "ERR_HTTP_FETCH_BLOCKED",
    "the destination is refused by the fetch policy",
);

#[derive(Default)]
pub(crate) struct FetchPolicy {
    /// Refuse destinations that resolve to an address only reachable from
    /// inside: loopback, the private ranges, link-local, and the rest of the
    /// space no host on the public internet answers on.
    pub(crate) deny_private: bool,
    /// Host names and address literals exempt from `deny_private`, lowercased.
    ///
    /// An exemption rather than an allowlist: a program that names the one
    /// internal service it means to call keeps saying nothing about the public
    /// hosts it already reaches, so adding the exemption cannot silently
    /// restrict something that used to work.
    pub(crate) allow: HashSet<String>,
}

impl FetchPolicy {
    fn exempts(&self, host: &str) -> bool {
        !self.allow.is_empty() && self.allow.contains(&host.to_ascii_lowercase())
    }

    /// Whether a resolved address may be connected to on behalf of `host`.
    pub(crate) fn permits(&self, host: &str, address: IpAddr) -> bool {
        if !self.deny_private || self.exempts(host) {
            return true;
        }
        !address_is_internal(address)
    }
}

fn policy_slot() -> &'static RwLock<Option<Arc<FetchPolicy>>> {
    static POLICY: std::sync::OnceLock<RwLock<Option<Arc<FetchPolicy>>>> =
        std::sync::OnceLock::new();
    POLICY.get_or_init(|| RwLock::new(None))
}

pub(crate) fn set_policy(policy: FetchPolicy) {
    let mut slot = match policy_slot().write() {
        Ok(slot) => slot,
        Err(poisoned) => poisoned.into_inner(),
    };
    *slot = Some(Arc::new(policy));
}

pub(crate) fn current_policy() -> Option<Arc<FetchPolicy>> {
    match policy_slot().read() {
        Ok(slot) => slot.clone(),
        Err(poisoned) => poisoned.into_inner().clone(),
    }
}

/// Whether an address belongs to a range that no host on the public internet
/// answers on, which is the same thing as saying it is reachable only from
/// somewhere inside.
///
/// The set is deliberately wider than "the three RFC 1918 blocks". Link-local
/// is here because `169.254.169.254` is the single most valuable target of this
/// attack; the shared, benchmarking and reserved blocks are here because a
/// destination the program cannot have meant is not worth leaving open.
pub(crate) fn address_is_internal(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(address) => ipv4_is_internal(address),
        IpAddr::V6(address) => ipv6_is_internal(address),
    }
}

fn ipv4_is_internal(address: Ipv4Addr) -> bool {
    let [a, b, ..] = address.octets();
    address.is_loopback()
        || address.is_private()
        || address.is_link_local()
        || address.is_broadcast()
        || address.is_multicast()
        // "This network", 0.0.0.0/8, rather than the unspecified address
        // alone. The whole block is unroutable, and several stacks answer an
        // address inside it from the local host, so `0.1.2.3` is another
        // spelling of a destination this policy exists to refuse.
        || a == 0
        // Carrier-grade NAT, 100.64.0.0/10.
        || (a == 100 && (64..128).contains(&b))
        // Benchmarking, 198.18.0.0/15.
        || (a == 198 && (b == 18 || b == 19))
        // Reserved for future use, 240.0.0.0/4.
        || a >= 240
}

fn ipv6_is_internal(address: Ipv6Addr) -> bool {
    // An IPv4 address written as IPv6 is still that IPv4 address.
    // `::ffff:169.254.169.254` reaches the metadata service exactly as the
    // dotted form does, so answering for the v6 shape without unwrapping it
    // would leave the whole filter one notation away from useless.
    if let Some(mapped) = address.to_ipv4_mapped() {
        return ipv4_is_internal(mapped);
    }
    let segments = address.segments();
    address.is_loopback()
        || address.is_unspecified()
        || address.is_multicast()
        // Unique local, fc00::/7.
        || (segments[0] & 0xfe00) == 0xfc00
        // Link-local unicast, fe80::/10.
        || (segments[0] & 0xffc0) == 0xfe80
        // The deprecated IPv4-compatible form, ::a.b.c.d, which is another
        // spelling of the same reachability. Loopback and unspecified share
        // this prefix and are already answered above.
        || segments[..6].iter().all(|part| *part == 0)
}

/// The gate a URL passes before it is dispatched, and again at every redirect.
///
/// It answers only for a host written as an address. A name is left to the
/// resolver, which is the only place that learns what it stands for, and
/// answering here on the name alone would be the check that DNS rebinding
/// walks straight through.
pub(crate) fn url_is_permitted(url: &reqwest::Url) -> bool {
    let Some(policy) = current_policy() else {
        return true;
    };
    if !policy.deny_private {
        return true;
    }
    let Some(host) = url.host_str() else {
        return true;
    };
    // `Url` hands back an IPv6 literal in its brackets, which do not parse.
    let literal = host.trim_start_matches('[').trim_end_matches(']');
    match literal.parse::<IpAddr>() {
        Ok(address) => policy.permits(host, address),
        Err(_) => true,
    }
}

/// The resolver every client is built with.
///
/// It stands in front of the system resolver so that the addresses a name
/// stands for are filtered before the connector can reach any of them. With no
/// policy set it answers exactly what the system answered, which is what keeps
/// the protection something a program opts into.
pub(crate) struct PolicyResolver;

impl reqwest::dns::Resolve for PolicyResolver {
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        Box::pin(async move {
            let host = name.as_str().to_owned();
            // Port zero: reqwest replaces it with the one the URL or the scheme
            // calls for. Only the address matters here.
            let resolved = tokio::net::lookup_host((host.as_str(), 0))
                .await?
                .collect::<Vec<_>>();
            let Some(policy) = current_policy() else {
                return Ok(Box::new(resolved.into_iter()) as reqwest::dns::Addrs);
            };
            let permitted = resolved
                .into_iter()
                .filter(|address| policy.permits(&host, address.ip()))
                .collect::<Vec<_>>();
            if permitted.is_empty() {
                // Every address this name stands for is refused. Failing the
                // resolution is what stops the connection: there is no address
                // left that the connector is allowed to try.
                return Err(
                    Box::new(BlockedDestination) as Box<dyn std::error::Error + Send + Sync>
                );
            }
            Ok(Box::new(permitted.into_iter()) as reqwest::dns::Addrs)
        })
    }
}

/// The marker a blocked resolution carries out through the transport.
///
/// The transport wraps it, so what arrives at the caller is a connect failure
/// whose chain contains this text. That is why the text is matched rather than
/// the type: by the time it is read it is no longer this value.
#[derive(Debug)]
pub(crate) struct BlockedDestination;

/// The marker written into the error chain, and read back out of it.
pub(crate) const BLOCKED_MARKER: &str = "tyrus fetch policy refused this destination";

impl std::fmt::Display for BlockedDestination {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(BLOCKED_MARKER)
    }
}

impl std::error::Error for BlockedDestination {}

/// The policy as generated code lays it out.
#[repr(C)]
pub struct FetchPolicyOptions {
    pub allow: crate::abi::TyrusStringArray,
    pub deny_private: bool,
}

/// `app.fetchPolicy({ allow: [...], denyPrivate: true })`.
///
/// The router is taken and checked but not stored, and that is worth being
/// plain about: this policy governs requests going **out**, which is the
/// client's business, while a router governs what comes **in**. It is written
/// on the router because that is where a program already declares `cors` and
/// `rateLimit`, and the effect is the process-wide one either way: a program
/// with two routers, or with none, gets the same policy, because what enforces
/// it is `fetch`.
///
/// Fails closed. A policy the runtime could not read is not a program that
/// should keep running with no policy, which is the one outcome a security
/// setting must never fail into.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_router_fetch_policy(
    router: *mut c_void,
    options: *const FetchPolicyOptions,
) -> i32 {
    if router.is_null() {
        return -1;
    }
    let Some(options) = options.as_ref() else {
        return -1;
    };
    let allow = &options.allow;
    if allow.length > allow.capacity || (allow.length > 0 && allow.data.is_null()) {
        eprintln!("error: fetchPolicy allow array has an invalid native layout");
        return -1;
    }
    let entries = if allow.length == 0 {
        &[][..]
    } else {
        std::slice::from_raw_parts(allow.data, allow.length)
    };
    let mut hosts = HashSet::with_capacity(entries.len());
    for entry in entries {
        let Ok(host) = std::str::from_utf8(entry.as_bytes()) else {
            eprintln!("error: fetchPolicy allow contains invalid UTF-8");
            return -1;
        };
        hosts.insert(host.to_ascii_lowercase());
    }
    set_policy(FetchPolicy {
        deny_private: options.deny_private,
        allow: hosts,
    });
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn internal(text: &str) -> bool {
        address_is_internal(text.parse().expect("a test address parses"))
    }

    #[test]
    fn the_metadata_service_is_internal_in_every_notation() {
        // The one destination this module exists for, written three ways.
        assert!(internal("169.254.169.254"));
        assert!(internal("::ffff:169.254.169.254"));
        assert!(internal("::ffff:a9fe:a9fe"));
    }

    #[test]
    fn the_private_and_loopback_ranges_are_internal() {
        for address in [
            "127.0.0.1",
            "10.0.0.5",
            "172.16.0.1",
            "172.31.255.255",
            "192.168.1.1",
            "0.0.0.0",
            // The rest of 0.0.0.0/8, not only the unspecified address.
            "0.1.2.3",
            "0.255.255.255",
            "100.64.0.1",
            "198.18.0.1",
            "240.0.0.1",
            "255.255.255.255",
            "::1",
            "::",
            "fc00::1",
            "fd00::1",
            "fe80::1",
        ] {
            assert!(internal(address), "{address} should be internal");
        }
    }

    #[test]
    fn public_addresses_are_not_internal() {
        // The neighbours of the blocked ranges are the ones a wrong mask
        // catches, so they are the ones worth naming: 172.15 and 172.32 sit on
        // either side of the /12, and 100.128 past the end of the /10.
        for address in [
            "1.1.1.1",
            "8.8.8.8",
            "172.15.255.255",
            "172.32.0.1",
            "100.128.0.1",
            "198.20.0.1",
            "2606:4700:4700::1111",
            "2001:db8::1",
        ] {
            assert!(!internal(address), "{address} should not be internal");
        }
    }

    #[test]
    fn an_exemption_is_matched_without_regard_to_case() {
        let policy = FetchPolicy {
            deny_private: true,
            allow: HashSet::from(["internal.example.com".to_string()]),
        };
        let address: IpAddr = "10.0.0.5".parse().unwrap();
        assert!(policy.permits("Internal.Example.COM", address));
        assert!(!policy.permits("other.example.com", address));
    }

    #[test]
    fn an_exemption_does_not_widen_the_policy_to_other_hosts() {
        // The exemption names one host; it must not turn into "private
        // addresses are fine now".
        let policy = FetchPolicy {
            deny_private: true,
            allow: HashSet::from(["10.0.0.5".to_string()]),
        };
        assert!(policy.permits("10.0.0.5", "10.0.0.5".parse().unwrap()));
        assert!(!policy.permits("10.0.0.6", "10.0.0.6".parse().unwrap()));
    }

    #[test]
    fn a_policy_that_denies_nothing_permits_everything() {
        let policy = FetchPolicy::default();
        assert!(policy.permits("localhost", "127.0.0.1".parse().unwrap()));
    }
}
