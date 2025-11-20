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

use std::path::{Component, PathBuf};

use axum::extract::FromRequestParts;
use hyper::StatusCode;
use nostr::key::PublicKey;

/// Parameters containing a repository author's public key and repository name.
#[derive(serde::Deserialize)]
pub struct PublicKeyAndRepoPath {
    /// The author's Nostr public key.
    pub public_key: PublicKey,
    /// The full repository name, including the `.git` suffix.
    pub repo_name:  String,
}

/// Either `git-upload-pack` or `git-receive-pack`
#[derive(serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ServiceName {
    GitUploadPack,
    GitReceivePack,
}

/// Query parameter containing the service name (`?service=<string>`)
#[derive(serde::Deserialize)]
pub struct ServiceQuery {
    /// The service name
    pub service: ServiceName,
}

/// An extractor that indecates what file to return its content, it's used with
/// `get_file_content` endpoint only.
pub struct GitFilePath(pub PathBuf);

impl ServiceName {
    /// Gets the service name without the `git-` prefix
    pub const fn name(&self) -> &'static str {
        match self {
            Self::GitUploadPack => "upload-pack",
            Self::GitReceivePack => "receive-pack",
        }
    }

    /// Gets the pkt-line header of the service
    pub const fn pkt_line_header(&self) -> &[u8] {
        match self {
            Self::GitUploadPack => "001e# service=git-upload-pack\n0000".as_bytes(),
            Self::GitReceivePack => "001f# service=git-receive-pack\n0000".as_bytes(),
        }
    }
}

impl<S> FromRequestParts<S> for GitFilePath
where
    S: Send + Sync,
{
    type Rejection = (StatusCode, &'static str);

    async fn from_request_parts(
        parts: &mut axum::http::request::Parts,
        _state: &S,
    ) -> Result<Self, Self::Rejection> {
        // Skip `/<npub>/repo.git/`
        let path = PathBuf::from(
            parts
                .uri
                .path()
                .trim_matches('/')
                .split('/')
                .skip(2)
                .collect::<Vec<_>>()
                .join("/"),
        );

        if path.components().any(|component| {
            matches!(
                component,
                Component::CurDir | Component::ParentDir | Component::Prefix(..)
            )
        }) {
            return Err((StatusCode::BAD_REQUEST, "Invalid path"));
        };

        if path.as_os_str() == "HEAD"
            || path.starts_with("objects/info/")
            || path.starts_with("objects/pack/")
        {
            Ok(Self(path.to_path_buf()))
        } else {
            Err((StatusCode::BAD_REQUEST, "Unknown path"))
        }
    }
}
