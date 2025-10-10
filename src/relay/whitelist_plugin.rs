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

use core::fmt;
use std::{net::SocketAddr, pin::Pin, sync::Arc};

use nostr::{
    event::{Event, TagStandard, Tags},
    key::PublicKey,
    util::BoxedFuture,
};
use nostr_relay_builder::builder::{PolicyResult, WritePolicy};
use parking_lot::RwLock;

use crate::ext_traits::RwlockVecExt;

type ExtraCheckFn<T> = for<'a> fn(
    Arc<RwLock<Vec<T>>>,
    Arc<RwLock<Vec<T>>>,
    &'a Event,
    &'a T,
) -> Pin<Box<dyn Future<Output = bool> + Send + 'a>>;

/// Manages a whitelist and blacklist, allowing only whitelisted items or
/// blocking blacklisted ones.
///
/// The `extra_check` function can be used to provide additional validation
/// logic.
#[derive(Debug)]
pub struct WhitelistPlugin<T: PartialEq + fmt::Debug + Send + Sync> {
    whitelist:   Arc<RwLock<Vec<T>>>,
    blacklist:   Arc<RwLock<Vec<T>>>,
    extract_fn:  fn(&Event) -> &T,
    extra_check: Option<ExtraCheckFn<T>>,
}

impl<T: PartialEq + fmt::Debug + Send + Sync> WhitelistPlugin<T> {
    /// Construct a new plugin
    pub fn new(
        whitelist: Arc<RwLock<Vec<T>>>,
        blacklist: Arc<RwLock<Vec<T>>>,
        extract_fn: fn(&Event) -> &T,
    ) -> Self {
        Self {
            whitelist,
            blacklist,
            extract_fn,
            extra_check: None,
        }
    }

    /// Adds an additional check function to further filter events.
    ///
    /// The function receives the whitelist, blacklist, event, and the result of
    /// `extract_fn`.
    ///
    /// Return `true` to allow the event or `false` to reject it.
    pub fn extra_check(mut self, f: ExtraCheckFn<T>) -> Self {
        self.extra_check = Some(f);
        self
    }
}

impl<T: PartialEq + fmt::Debug + Send + Sync> WritePolicy for WhitelistPlugin<T> {
    fn admit_event<'a>(
        &'a self,
        event: &'a Event,
        _: &'a SocketAddr,
    ) -> BoxedFuture<'a, PolicyResult> {
        Box::pin(async move {
            let data = (self.extract_fn)(event);

            let is_blacklisted = self.blacklist.contains(data);
            // It's whitelisted if the whitelist is empty or it's whitelisted
            let is_whitelisted = self.whitelist.is_empty() || self.whitelist.contains(data);
            // For lazy evaluation
            let extra_fn_result = async || {
                if let Some(f) = self.extra_check {
                    return f(
                        Arc::clone(&self.whitelist),
                        Arc::clone(&self.blacklist),
                        event,
                        data,
                    )
                    .await;
                }
                false
            };

            // Accept the event if `data` is not blacklisted and either whitelisted or
            // approved by `extra_fn`. Otherwise, reject the event.
            if !is_blacklisted && (is_whitelisted || extra_fn_result().await) {
                PolicyResult::Accept
            } else {
                PolicyResult::Reject("this event is not allowed here".to_owned())
            }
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
