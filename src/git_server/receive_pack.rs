// n34-relay - A nostr GRASP relay implementation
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

use axum::{
    Extension,
    body::Bytes,
    extract::Path,
    response::{IntoResponse, Response},
};
use hyper::StatusCode;
use nostr::nips::nip19::ToBech32;

use super::{git_command::GitCommand, utils};
use crate::router_state::RouterState;

/// Represents a ref update pkt-line in a Git protocol.
#[derive(Debug)]
pub(crate) struct RefUpdatePkt<'a> {
    /// The new commit hash.
    pub new_commit: &'a str,
    /// The name of the reference (e.g., "refs/heads/master").
    pub ref_name:   &'a str,
}

impl<'a> RefUpdatePkt<'a> {
    /// Parses the ref update pkt-line from bytes, extracting new commit and
    /// ref name.
    ///
    /// The pkt-line must start with a 4-byte hex length followed by the
    /// content.
    pub fn parse(bytes: &'a [u8]) -> Result<Self, &'static str> {
        if bytes.len() < 4 {
            return Err("Invalid pkt-line: input too short (must be at least 4 bytes)");
        }

        let pkt_len = u16::from_str_radix(
            str::from_utf8(&bytes[..4]).map_err(|_| "Invalid pkt-line length: not valid UTF-8")?,
            16,
        )
        .map_err(|_| "Invalid pkt-line length: not valid hex")?;

        if bytes.len() < pkt_len as usize {
            return Err("Invalid pkt-line: declared length exceeds data length");
        }

        let content = str::from_utf8(&bytes[4..pkt_len as usize])
            .map_err(|_| "Invalid pkt-line content: not valid UTF-8")?;

        let mut parts = content.splitn(3, ' ');

        _ = parts.next().ok_or("Missing old commit hash")?;
        let new_commit = parts.next().ok_or("Missing new commit hash")?;
        let ref_and_rest = parts.next().ok_or("Missing ref name")?;

        // ref_name ends at NUL (if capabilities present) or newline
        let ref_name = ref_and_rest
            .split_once('\0')
            .map(|(name, _caps)| name)
            .unwrap_or(ref_and_rest)
            .trim_end_matches('\n');

        Ok(Self {
            new_commit,
            ref_name,
        })
    }

    /// Checks if the new commit is a zero hash.
    #[inline]
    pub fn is_delete(&self) -> bool {
        self.new_commit.chars().all(|c| c == '0')
    }
}

/// Handles a git-receive-pack request for a repository.
/// Verifies the repository exists and processes the received pack data.
/// Returns a successful response with the pack data or an appropriate error.
pub async fn receive_pack(
    Extension(state): Extension<Arc<RouterState>>,
    Path(params): Path<super::PublicKeyAndRepoPath>,
    body: Bytes,
) -> Response {
    let Some(repo_path) = state.repo_path(&params.public_key, &params.repo_name) else {
        return (StatusCode::NOT_FOUND, "Repository not found").into_response();
    };

    let ref_update = match RefUpdatePkt::parse(body.as_ref()) {
        Ok(ref_update) => ref_update,
        Err(err) => return (StatusCode::BAD_REQUEST, err).into_response(),
    };

    tracing::debug!(
        "Ref update: {ref_update:?} of repo `{}/{}.git`",
        params.public_key.to_bech32().expect("Infallible"),
        params.repo_name
    );

    if let Err(err_msg) =
        utils::is_legal_push(&ref_update, Arc::clone(&state.database), &params).await
    {
        return utils::git_receive_pack_error(err_msg);
    }

    match GitCommand::new(&state.config.grasp.git_path, &repo_path)
        .receive_pack(&body)
        .await
    {
        Ok(response_body) => {
            Response::builder()
                .status(StatusCode::OK)
                .header("Content-Type", "application/x-git-receive-pack-result")
                .header("Connection", "Keep-Alive")
                .header("Transfer-Encoding", "chunked")
                .header("X-Content-Type-Options", "nosniff")
                .body(response_body)
                .expect("valid response")
        }
        Err(err_msg) => (StatusCode::INTERNAL_SERVER_ERROR, err_msg).into_response(),
    }
}
