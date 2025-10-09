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

use std::sync::Arc;

use nostr_lmdb::NostrLmdbBuilder;
use nostr_relay_builder::{
    LocalRelay,
    RelayBuilder,
    builder::{RateLimit, RelayBuilderNip42, RelayBuilderNip42Mode},
};

use crate::{
    errors::{RelayError, RelayResult},
    relay_config::RelayConfig,
};

/// A plugin to check the event size.
mod event_size_plugin;
/// Plugin that manages a whitelist and blacklist, allowing only whitelisted
/// items or blocking blacklisted ones.
mod whitelist_plugin;

/// Build a relay from the config
pub async fn build_relay(config: &RelayConfig) -> RelayResult<LocalRelay> {
    let mut relay_builder = RelayBuilder::default()
        .addr(config.net.ip)
        .port(config.net.port)
        .min_pow(config.relay.min_pow)
        .rate_limit(RateLimit::from(config.ratelimit.clone()))
        .database(
            NostrLmdbBuilder::new(&config.lmdb.dir)
                .map_size(config.lmdb.map_size)
                .max_readers(config.lmdb.max_readers)
                .additional_dbs(config.lmdb.additional_dbs)
                .build()?,
        )
        .write_policy(event_size_plugin::EventSizePlugin(
            config.relay.max_event_size,
        ))
        .write_policy(whitelist_plugin::WhitelistPlugin::new(
            Arc::clone(&config.relay.allowed_kinds),
            Arc::clone(&config.relay.disallowed_kinds),
            |event| &event.kind,
        ))
        .write_policy(
            whitelist_plugin::WhitelistPlugin::new(
                Arc::clone(&config.relay.whitelist),
                Arc::clone(&config.relay.blacklist),
                |event| &event.pubkey,
            )
            .extra_check(|whitelist, _, event, _| {
                Box::pin(async move {
                    let whitelist_lock = whitelist.read();
                    whitelist_plugin::public_keys(&event.tags).any(|p| whitelist_lock.contains(p))
                })
            }),
        );

    if config.relay.nip42 {
        relay_builder = relay_builder.nip42(RelayBuilderNip42 {
            mode: RelayBuilderNip42Mode::Both,
        })
    }

    if let Some(max_connections) = config.relay.max_connections {
        relay_builder = relay_builder.max_connections(max_connections)
    }

    LocalRelay::new(relay_builder)
        .await
        .map_err(|err| RelayError::Relay(format!("Failed to setup a relay: {err}")))
}
