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

pub use self::{grpc_manager::GrpcError, rhai_manager::RhaiPluginsError};
use crate::{
    errors::{RelayError, RelayResult},
    relay_config::RelayConfig,
};

/// A plugin to check the event size.
mod event_size_plugin;
/// gRPC plugins manager
mod grpc_manager;
/// Plugins manager
mod plugins_manager;
/// Rhai plugins manager
mod rhai_manager;
/// Plugins that manages a whitelist and blacklist
mod whitelist_plugins;

/// Build a relay from the config
pub async fn build_relay(config: &RelayConfig) -> RelayResult<LocalRelay> {
    let plugins = plugins_manager::PluginsManager::default()
        .add_all(event_size_plugin::EventSizePlugin(
            config.relay.max_event_size,
        ))
        .add_all(whitelist_plugins::PubKeyBlacklist(Arc::clone(
            &config.relay.blacklist,
        )))
        .add_all(whitelist_plugins::KindBlacklist(Arc::clone(
            &config.relay.disallowed_kinds,
        )))
        .add_all(whitelist_plugins::KindWhitelist(Arc::clone(
            &config.relay.allowed_kinds,
        )))
        .add_any(whitelist_plugins::PubKeyWhiteList(Arc::clone(
            &config.relay.whitelist,
        )))
        .add_any(whitelist_plugins::MentionedPubKey(Arc::clone(
            &config.relay.whitelist,
        )));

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
        .write_policy(plugins);

    if !config.plugins.grpc.is_empty() {
        let grpc_plugins =
            grpc_manager::GrpcPluginsManager::with_services(&config.plugins.grpc).await?;

        relay_builder = relay_builder
            .write_policy(grpc_plugins.clone())
            .query_policy(grpc_plugins);
    }

    if !config.plugins.rhai.plugins.is_empty() {
        let (worker_tx, worker_rx) = flume::bounded(1024);
        let runner = Arc::new(rhai_manager::RhaiPluginsRunner::new(config)?);
        let caller = rhai_manager::PluginCaller(worker_tx);

        for _ in 0..config.plugins.rhai.workers.get() {
            rhai_manager::RhaiWorker::create(worker_rx.clone(), Arc::clone(&runner));
        }

        relay_builder = relay_builder
            .write_policy(caller.clone())
            .query_policy(caller)
    }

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
