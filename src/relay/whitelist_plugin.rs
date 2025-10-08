// n34-relay - A GRASP implementation
// Copyright (C) 2025 Awiteb <a@4rs.nl>
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU Affero General Public License as published
// by the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
// GNU Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see <https://gnu.org/licenses/agpl-3.0>.

use std::{net::SocketAddr, sync::Arc};

use nostr::{
    event::{Event, TagStandard, Tags},
    key::PublicKey,
    util::BoxedFuture,
};
use nostr_relay_builder::builder::{PolicyResult, WritePolicy};
use parking_lot::RwLock;

use crate::ext_traits::PublicKeysExt;

/// Plugin that manages a whitelist and blacklist, allowing only whitelisted
/// keys or blocking blacklisted ones.
#[derive(Debug)]
pub struct WhitelistPlugin {
    whitelist: Arc<RwLock<Vec<PublicKey>>>,
    blacklist: Arc<RwLock<Vec<PublicKey>>>,
}

impl WhitelistPlugin {
    /// Construct a new plugin
    pub fn new(
        whitelist: Arc<RwLock<Vec<PublicKey>>>,
        blacklist: Arc<RwLock<Vec<PublicKey>>>,
    ) -> Self {
        Self {
            whitelist,
            blacklist,
        }
    }
}

impl WritePolicy for WhitelistPlugin {
    fn admit_event<'a>(
        &'a self,
        event: &'a Event,
        _: &'a SocketAddr,
    ) -> BoxedFuture<'a, PolicyResult> {
        Box::pin(async move {
            if self.blacklist.contains(&event.pubkey) {
                return PolicyResult::Reject("you are banned from posting here".to_owned());
            }

            let whitelist = self.whitelist.read();
            if !whitelist.is_empty()
                && (!whitelist.contains(&event.pubkey)
                    || !public_keys(&event.tags).any(|p| whitelist.contains(p)))
            {
                return PolicyResult::Reject("not allowed to write".to_owned());
            }

            PolicyResult::Accept
        })
    }
}

/// Returns all the public keys in the tags
pub fn public_keys(tags: &Tags) -> impl Iterator<Item = &PublicKey> {
    tags.iter().filter_map(|tag| {
        match tag.as_standardized()? {
            TagStandard::PublicKey { public_key, .. } => Some(public_key),
            TagStandard::PublicKeyReport(pkey, ..) => Some(pkey),
            TagStandard::Coordinate { coordinate, .. } => Some(&coordinate.public_key),
            _ => None,
        }
    })
}
