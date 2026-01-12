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

use axum::{body::Body, response::Response};
use hyper::{HeaderMap, StatusCode};
use nostr::{
    event::{Event, Kind, TagKind, TagStandard},
    filter::Filter,
};
use nostr_database::NostrDatabase;

use crate::git_server::{PublicKeyAndRepoPath, receive_pack::RefUpdatePkt};

/// Checks if the provided headers contain the `Git-Protocol: version=2` header.
pub fn contains_git_v2(headers: &HeaderMap) -> bool {
    headers
        .get("Git-Protocol")
        .is_some_and(|value| value == "version=2")
}

/// Formats an error message using Git's pkt-line sideband protocol.
/// This ensures the error is displayed to the user in their git client.
fn git_error_response(message: &str) -> Vec<u8> {
    let mut response = Vec::new();

    // Format error for sideband 3 (error channel)
    // Sideband format: pkt-line with first byte being the band number
    let error_msg = format!("\x03error: {}\n", message);
    let pkt_line = format!("{:04x}{}", error_msg.len() + 4, error_msg);
    response.extend_from_slice(pkt_line.as_bytes());

    // End with flush packet
    response.extend_from_slice(b"0000");

    response
}

/// Creates an error response that Git clients will display to users.
pub fn git_receive_pack_error(message: &str) -> Response {
    let body = git_error_response(message);

    Response::builder()
        .status(StatusCode::OK)
        .header("Content-Type", "application/x-git-receive-pack-result")
        .body(Body::from(body))
        .expect("valid response")
}

/// Extract the refs from the repository state event
#[inline]
fn extract_refs(repo_state: &Event) -> impl Iterator<Item = (&str, &str)> {
    repo_state.tags.iter().filter_map(|tag| {
        let tag_kind = tag.as_slice().first()?.as_str();
        if tag_kind.starts_with("refs/")
            && let Some(commit_id) = tag.content()
        {
            return Some((tag_kind, commit_id));
        }
        None
    })
}

/// Check if the push should be continue, if not return the error message
pub async fn is_legal_push<'a>(
    ref_update: &RefUpdatePkt<'a>,
    db: Arc<dyn NostrDatabase>,
    repo: &PublicKeyAndRepoPath,
) -> Result<(), &'static str> {
    // TODO: Use `Kind::30618` in nostr@0.44.0
    const REPO_STATE_KIND: Kind = Kind::Custom(30618);

    // Repo announcement from the author
    let Some(repo_announcement) = db
        .query(
            Filter::new()
                .author(repo.public_key)
                .identifier(&repo.repo_name)
                .kind(Kind::GitRepoAnnouncement),
        )
        .await
        .map_err(|_| "Database error. Try to push later :(")?
        .first_owned()
    else {
        return Err(
            "No repository announcement found. It should be there but it's not. Broadcast it \
             please :)",
        );
    };

    let maintainers = repo_announcement
        .tags
        .find_standardized(TagKind::Maintainers)
        .map(|m| {
            if let TagStandard::GitMaintainers(pubkeys) = m {
                return pubkeys.as_slice();
            }
            unreachable!("TagKind::Maintainers")
        })
        .to_owned()
        .unwrap_or(&[]);

    // Repo state event from the author or one of the maintainers
    let Some(repo_state) = db
        .query(
            Filter::new()
                .author(repo.public_key)
                .authors(maintainers.iter().copied())
                .identifier(&repo.repo_name)
                .kind(REPO_STATE_KIND),
        )
        .await
        .map_err(|_| "Database error. Try to push later :(")?
        .first_owned()
    else {
        return Err("No repository state announcements found. Broadcast it to the relay first");
    };

    let ref_commit = extract_refs(&repo_state)
        .find_map(|(name, commit)| (ref_update.ref_name == name).then_some(commit));

    // Return an error if the ref is not found and the operation is not a delete
    if ref_commit.is_none() && !ref_update.is_delete() {
        return Err("Reference not found. Ensure the ref exists before updating.");
    }

    // Return an error if attempting to delete a ref that is still present in the
    // repository state
    if ref_commit.is_some() && ref_update.is_delete() {
        return Err("Cannot delete a ref that is currently in the repository state.");
    }

    // Return an error if the ref's current commit doesn't match the new commit
    if let Some(commit) = ref_commit
        && commit != ref_update.new_commit
    {
        return Err("The new commit does not match the repository state. Update the state first.");
    }

    // Accept if:
    // - ref is not found the the commit is delete
    // - ref is found and match the new commit
    Ok(())
}
