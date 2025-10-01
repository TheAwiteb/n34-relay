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

use nostr_relay_builder::LocalRelay;

use crate::relay_config::RelayConfig;

/// Router state.
pub struct RouterState {
    /// Configuration settings for the relay.
    pub config: RelayConfig,
    /// The local relay instance being managed.
    pub relay:  LocalRelay,
}

impl RouterState {
    /// Creates a new router state.
    pub fn new(config: RelayConfig, relay: LocalRelay) -> Self {
        Self { config, relay }
    }
}
