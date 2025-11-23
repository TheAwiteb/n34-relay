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

use std::{fmt, net::SocketAddr, sync::Arc};

use nostr::{event::Event, filter::Filter, util::BoxedFuture};
use nostr_relay_builder::builder::{PolicyResult, QueryPolicy, WritePolicy};

/// Manages plugins that validate events and queries.
///
/// Plugins are divided into two groups:
/// - `all`: All plugins must accept the event/query
/// - `any`: At least one plugin must accept the event/query
///
/// First checks all `all` plugins, then checks `any` plugins. For example:
/// - Blacklists (keys, kinds, sizes) would be `all` plugins
/// - Whitelists could be either, with `any` allowing alternatives (like
///   whitelisted mentions)
#[derive(Clone)]
pub struct PluginsManager {
    /// Plugins where any one can accept the event/query
    any_plugins: Arc<Vec<Box<dyn RelayPlugin>>>,
    /// Plugins where all must accept the event/query
    all_plugins: Arc<Vec<Box<dyn RelayPlugin>>>,
}

/// Builder of [PluginsManager]
#[derive(Default)]
pub struct PluginsManagerBuilder {
    /// Plugins where any one can accept the event/query
    any_plugins: Vec<Box<dyn RelayPlugin>>,
    /// Plugins where all must accept the event/query
    all_plugins: Vec<Box<dyn RelayPlugin>>,
}

/// Plugin interface for validating relay events and queries
pub trait RelayPlugin: Send + Sync {
    /// Checks whether to accept an event
    fn check_event<'a>(&'a self, _event: &'a Event) -> BoxedFuture<'a, Result<(), String>> {
        Box::pin(async { Ok(()) })
    }

    /// Checks whether to accept a query
    fn check_query<'a>(&'a self, _query: &'a Filter) -> BoxedFuture<'a, Result<(), String>> {
        Box::pin(async { Ok(()) })
    }
}

impl PluginsManagerBuilder {
    /// Adds an `any` plugin.
    ///
    /// executing after `all` plugins in order.
    pub fn add_any<P>(mut self, plugin: P) -> Self
    where
        P: RelayPlugin + 'static,
    {
        self.any_plugins.push(Box::new(plugin));
        self
    }

    /// Adds an `all` plugin.
    ///
    /// executing in order.
    pub fn add_all<P>(mut self, plugin: P) -> Self
    where
        P: RelayPlugin + 'static,
    {
        self.all_plugins.push(Box::new(plugin));
        self
    }

    /// Build the plugins manager
    pub fn build(self) -> PluginsManager {
        PluginsManager {
            any_plugins: Arc::new(self.any_plugins),
            all_plugins: Arc::new(self.all_plugins),
        }
    }
}

impl WritePolicy for PluginsManager {
    fn admit_event<'a>(
        &'a self,
        event: &'a Event,
        _: &'a SocketAddr,
    ) -> BoxedFuture<'a, PolicyResult> {
        Box::pin(async {
            for plugin in self.all_plugins.as_ref() {
                if let Err(reject_msg) = plugin.check_event(event).await {
                    return PolicyResult::Reject(reject_msg);
                }
            }

            if self.any_plugins.is_empty() {
                return PolicyResult::Accept;
            }

            let mut reject_msg = None;
            for plugin in self.any_plugins.as_ref() {
                match plugin.check_event(event).await {
                    Ok(_) => return PolicyResult::Accept,
                    Err(msg) if reject_msg.is_none() => reject_msg = Some(msg),
                    // For subsequent rejections, we don't need to store the message
                    _ => {}
                }
            }

            PolicyResult::Reject(reject_msg.expect(
                "Expected at least one rejection message since no plugin accepted the event",
            ))
        })
    }
}

impl QueryPolicy for PluginsManager {
    fn admit_query<'a>(
        &'a self,
        query: &'a Filter,
        _: &'a SocketAddr,
    ) -> BoxedFuture<'a, PolicyResult> {
        Box::pin(async {
            for plugin in self.all_plugins.as_ref() {
                if let Err(reject_msg) = plugin.check_query(query).await {
                    return PolicyResult::Reject(reject_msg);
                }
            }

            if self.any_plugins.is_empty() {
                return PolicyResult::Accept;
            }

            let mut reject_msg = None;
            for plugin in self.any_plugins.as_ref() {
                match plugin.check_query(query).await {
                    Ok(_) => return PolicyResult::Accept,
                    Err(msg) if reject_msg.is_none() => reject_msg = Some(msg),
                    // For subsequent rejections, we don't need to store the message
                    _ => {}
                }
            }

            PolicyResult::Reject(reject_msg.expect(
                "Expected at least one rejection message since no plugin accepted the event",
            ))
        })
    }
}

impl fmt::Debug for PluginsManager {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PluginsManager")
            .field("any_plugins", &self.any_plugins.len())
            .field("all_plugins", &self.all_plugins.len())
            .finish()
    }
}
