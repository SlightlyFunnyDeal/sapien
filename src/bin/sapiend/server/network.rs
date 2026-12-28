//! Networks, by which people are counted, and kept out if they have to be.

use std::fmt::{self, Display, Formatter};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// The most bits a network has for IPv6. Whoever has one address there has all of them
/// that begin with the same 64 bits.
const LONGEST: u8 = 64;

/// The addresses that begin with the same bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct Network {
    /// The first of them.
    address: IpAddr,
    /// How many bits they have in common.
    length: u8,
}

impl Network {
    /// The one somebody comes from: an address, or its /64 for IPv6.
    ///
    /// shortcut: whoever has a /48 has 65,536 of these. Count those too once somebody
    /// makes use of it. Until then a ban can name the /48.
    pub fn of(address: IpAddr) -> Self {
        Self::new(address.to_canonical(), u8::MAX)
    }

    fn new(address: IpAddr, length: u8) -> Self {
        match address {
            IpAddr::V4(address) => {
                let length = length.min(32);
                let mask = u32::MAX.unbounded_shl(32 - u32::from(length));
                Self {
                    address: Ipv4Addr::from_bits(address.to_bits() & mask).into(),
                    length,
                }
            }
            IpAddr::V6(address) => {
                let length = length.min(LONGEST);
                let mask = u128::MAX.unbounded_shl(128 - u32::from(length));
                Self {
                    address: Ipv6Addr::from_bits(address.to_bits() & mask).into(),
                    length,
                }
            }
        }
    }

    /// Reads an address, or a network such as `192.0.2.0/24`.
    pub fn read(text: &str) -> Option<Self> {
        let Some((address, length)) = text.split_once('/') else {
            return text.parse().ok().map(Self::of);
        };
        let (address, length): (IpAddr, u8) = (address.parse().ok()?, length.parse().ok()?);
        let most = if address.is_ipv4() { 32 } else { 128 };
        // Nobody comes from an IPv4 address that is written as an IPv6 one.
        let is_one = length <= most && address == address.to_canonical();
        is_one.then(|| Self::new(address, length))
    }

    /// Whether somebody who comes from `other` is in it.
    pub fn holds(self, other: Self) -> bool {
        Self::new(other.address, self.length) == self
    }
}

impl Display for Network {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let Self { address, length } = self;
        match address {
            IpAddr::V4(address) if *length == 32 => write!(f, "{address}"),
            _ => write!(f, "{address}/{length}"),
        }
    }
}
