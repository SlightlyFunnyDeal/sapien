//! Who may not play here, which whoever runs the server writes down in a file.

use std::collections::HashSet;

use russh::keys::ssh_key::Fingerprint;
use sapien::host::Who;

use super::network::Network;

/// The keys and the networks that are kept out.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Bans {
    keys: HashSet<Who>,
    networks: Vec<Network>,
}

impl Bans {
    /// Reads a list: each line begins with a key's fingerprint, an address or a network, and
    /// goes on as whoever wrote it likes. Returns the numbers of the lines that make no
    /// sense too, which are left out.
    pub fn read(text: &str) -> (Self, Vec<usize>) {
        let (mut bans, mut wrong) = (Self::default(), Vec::new());
        for (line, number) in text.lines().zip(1..) {
            let whom = line.split_whitespace().next();
            let Some(whom) = whom.filter(|whom| !whom.starts_with('#')) else {
                continue;
            };
            if let Ok(Fingerprint::Sha256(key)) = whom.parse() {
                bans.keys.insert(Who(key));
            } else if let Some(network) = Network::read(whom) {
                bans.networks.push(network);
            } else {
                wrong.push(number);
            }
        }
        (bans, wrong)
    }

    /// Whether whoever has this key, or comes from this network, is kept out.
    pub fn has(&self, who: Who, from: Network) -> bool {
        self.keys.contains(&who) || self.networks.iter().any(|network| network.holds(from))
    }

    /// How many there are.
    pub fn len(&self) -> usize {
        self.keys.len() + self.networks.len()
    }
}
