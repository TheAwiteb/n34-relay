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

use std::net::{IpAddr, Ipv4Addr};
use std::path::PathBuf;
use std::sync::Arc;

use parking_lot::RwLock;

use crate::pathes;

/// `NetworkConfig` defaults
pub mod net {
    use super::*;

    pub const fn ip_addr() -> IpAddr {
        IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1))
    }

    pub const fn port() -> u16 {
        3598
    }
}

/// `LmdbConfig` defaults
pub mod lmdb {
    use super::*;

    pub fn dir() -> PathBuf {
        pathes::lmdb_dir_path()
    }

    pub const fn map_size() -> usize {
        if cfg!(target_pointer_width = "32") {
            1024 * 1024 * 1024 * 4
        } else {
            1024 * 1024 * 1024 * 32
        }
    }

    pub const fn max_readers() -> u32 {
        126
    }

    pub const fn additional_dbs() -> u32 {
        0
    }
}

/// `RatelimitConfig` defaults
pub mod ratelimit {
    pub const fn max_queries() -> usize {
        500
    }

    pub const fn events_per_minute() -> u32 {
        120
    }
}

/// `RelayConfig` defaults
pub mod relay {
    pub const fn nip42() -> bool {
        false
    }

    pub const fn max_connections() -> Option<usize> {
        None
    }

    pub const fn min_pow() -> u8 {
        0
    }

    pub const fn max_event_size() -> usize {
        1024 * 150
    }

    pub const fn git_plugin() -> bool {
        true
    }
}

impl Default for super::NetworkConfig {
    fn default() -> Self {
        use net::*;

        Self {
            ip:   ip_addr(),
            port: port(),
        }
    }
}

impl Default for super::LmdbConfig {
    fn default() -> Self {
        use lmdb::*;

        Self {
            dir:            dir(),
            map_size:       map_size(),
            max_readers:    max_readers(),
            additional_dbs: additional_dbs(),
        }
    }
}

impl Default for super::RatelimitConfig {
    fn default() -> Self {
        use ratelimit::*;

        Self {
            max_queries:       max_queries(),
            events_per_minute: events_per_minute(),
        }
    }
}

impl Default for super::CoreConfig {
    fn default() -> Self {
        use relay::*;

        Self {
            domain:          String::new(),
            nip42:           nip42(),
            max_connections: max_connections(),
            min_pow:         min_pow(),
            max_event_size:  max_event_size(),
            git_plugin:      git_plugin(),
            whitelist:       Arc::new(RwLock::new(Vec::new())),
            blacklist:       Arc::new(RwLock::new(Vec::new())),
            admins:          Arc::new(RwLock::new(Vec::new())),
        }
    }
}
