//! Adapted from ka1qux/clancy-larp d2050385 (CLANCY_HEAP_NONUNIFORM), with the
//! RDNA 2 lighting program and the kept marks ([`protect_marks`]) from
//! MrEikka/jaxe v2026.12.18.6 and .7 (`JAXE_HEAP_NONUNIFORM`, issue #149;
//! GPL-3.0-or-later), ported via vodka-rdna.
//!
//! Projected decals and indirect lighting: a descriptor index joined after a
//! per-lane branch can be a slot in some lanes and zero in others. On RX 6000
//! (RDNA 2) cards sharing that slot can select an incompatible view and fault.

use super::super::{bitcode::V, by_hash, lower};
use std::sync::OnceLock;

/// Projected decals.
const DECAL: u64 = 0x3e28_ebd6_128b_d351;
/// Indirect lighting.
const LIGHTING: u64 = 0x3e7c_51f5_a390_d0f0;
/// The programs kept per lane by default on RDNA 2 (RX 6000) cards.
const RDNA2_PROGRAMS: &[u64] = &[DECAL, LIGHTING];

struct Policy {
    include_default: bool,
    forced: bool,
    hashes: Vec<u64>,
}

impl Policy {
    fn parse(value: &str) -> Self {
        let value = value.trim().to_ascii_lowercase();
        let mut hashes = Vec::new();
        let mut include_default = false;
        let mut forced = false;
        match value.as_str() {
            "off" | "0" | "none" | "false" | "no" => {}
            "on" | "1" | "true" | "yes" => forced = true,
            list => {
                for item in list.split(',').map(str::trim) {
                    if item == "default" {
                        include_default = true;
                    } else {
                        let digits = item.strip_prefix("0x").unwrap_or(item);
                        if digits.len() == 16
                            && digits.bytes().all(|b| b.is_ascii_hexdigit())
                            && let Ok(hash) = u64::from_str_radix(digits, 16)
                        {
                            hashes.push(hash);
                        }
                    }
                }
                include_default |= hashes.is_empty();
            }
        }
        Self {
            include_default,
            forced,
            hashes,
        }
    }

    fn applies(&self, hash: u64, amd: bool, rdna2: bool) -> bool {
        let host_default = amd && rdna2 && RDNA2_PROGRAMS.contains(&hash);
        hash != 0
            && (((self.include_default || self.forced) && host_default)
                || (self.forced && hash == DECAL)
                || self.hashes.contains(&hash))
    }
}

fn policy() -> &'static Policy {
    static POLICY: OnceLock<Policy> = OnceLock::new();
    POLICY.get_or_init(|| Policy::parse(&std::env::var("LARP_HEAP_NONUNIFORM").unwrap_or_default()))
}

pub(super) fn for_index(index: V, per_lane: bool) -> bool {
    if per_lane || matches!(index, V::Const(_)) {
        return per_lane;
    }
    policy().applies(
        by_hash::current_hash(),
        lower::host_is_amd(),
        lower::host_is_rdna2(),
    )
}

pub(super) fn protect_marks() -> bool {
    let (hash, amd, rdna2) = (
        by_hash::current_hash(),
        lower::host_is_amd(),
        lower::host_is_rdna2(),
    );
    policy().applies(hash, amd, rdna2)
        && ((hash == DECAL && amd) || (amd && rdna2 && RDNA2_PROGRAMS.contains(&hash)))
}
