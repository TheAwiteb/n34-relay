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

use std::fs;

use axum::http::{HeaderMap, HeaderValue};

use crate::{
    errors::{RelayError, RelayResult},
    pathes,
};

/// Opens the logs file for writing. If the file size exceeds 5MB, it is opened
/// in write mode, otherwise in append mode.
pub fn logs_file() -> RelayResult<fs::File> {
    const FIVE_MB: u64 = 1024 * 1024 * 5;

    let logs_path = pathes::logs_file_path();
    if let Some(parent) = logs_path.parent()
        && !parent.exists()
    {
        fs::create_dir_all(parent)
            .map_err(|err| RelayError::Fs(parent.to_path_buf(), err.to_string()))?;
    }

    _ = fs::File::create_new(&logs_path);

    let is_large = if let Ok(file) = fs::File::open(&logs_path)
        && let Ok(metadata) = file.metadata()
    {
        metadata.len() >= FIVE_MB
    } else {
        false
    };

    fs::OpenOptions::new()
        .write(true)
        .append(!is_large)
        .truncate(is_large)
        .open(&logs_path)
        .map_err(|err| RelayError::Fs(logs_path, err.to_string()))
}

/// Checks if the provided headers indicate an upgrade to a WebSocket
/// connection.
pub fn is_ws_upgrade(headers: &HeaderMap<HeaderValue>) -> bool {
    headers
        .get("connection")
        .and_then(|con_value| con_value.to_str().ok())
        .is_some_and(|value_str| value_str.to_lowercase() == "upgrade")
        && headers
            .get("upgrade")
            .and_then(|con_value| con_value.to_str().ok())
            .is_some_and(|value_str| value_str.to_lowercase() == "websocket")
}

/// Checks if the provided headers indicate a NIP-86 request
pub fn is_nip86_req(headers: &HeaderMap<HeaderValue>) -> bool {
    headers
        .get("content-type")
        .and_then(|content_value| content_value.to_str().ok())
        .is_some_and(|content_str| content_str.to_lowercase() == "application/nostr+json+rpc")
}

/// Returns the content of the homepage if the file exists, otherwise the
/// default homepage
pub fn homepage_content() -> String {
    let homepage_path = pathes::homepage_file_path();

    if homepage_path.exists()
        && let Ok(content) = fs::read_to_string(&homepage_path)
    {
        content
    } else {
        include_str!("default-homepage.html").replace("{{VERSION}}", env!("CARGO_PKG_VERSION"))
    }
}
