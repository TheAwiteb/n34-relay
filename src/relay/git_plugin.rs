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

use std::net::SocketAddr;

use nostr::{
    event::{Event, Kind},
    util::BoxedFuture,
};
use nostr_relay_builder::builder::{PolicyResult, WritePolicy};

const ALLOWED_KINDS: [Kind; 35] = [
    Kind::Metadata,
    Kind::RelayList,
    Kind::ContactList,
    Kind::MuteList,
    Kind::OpenTimestamps,
    Kind::EncryptedDirectMessage,
    Kind::Comment,
    Kind::Reaction,
    Kind::Emojis,
    Kind::EmojiSet,
    Kind::GitRepoAnnouncement,
    Kind::GitPatch,
    Kind::GitIssue,
    Kind::Custom(1618),  // PR
    Kind::Custom(1619),  // PR-update
    Kind::Custom(10317), // User grasp list
    Kind::GitStatusOpen,
    Kind::GitStatusApplied,
    Kind::GitStatusClosed,
    Kind::GitStatusDraft,
    Kind::Reporting,
    Kind::InboxRelays,
    Kind::GiftWrap,
    Kind::CodeSnippet,
    Kind::UserStatus,
    Kind::EventDeletion,
    Kind::ZapPrivateMessage,
    Kind::ZapRequest,
    Kind::ZapReceipt,
    Kind::CashuWallet,
    Kind::CashuWalletUnspentProof,
    Kind::CashuWalletSpendingHistory,
    Kind::Custom(10019), // Nutzap informational event
    Kind::Custom(9321),  // Nutzap event
    Kind::Custom(7376),  // Updating nutzap-redemption history
];

/// A plugin to allow git-stuff only.
#[derive(Debug)]
pub struct GitPlugin;

impl WritePolicy for GitPlugin {
    fn admit_event<'a>(
        &'a self,
        event: &'a Event,
        _: &'a SocketAddr,
    ) -> BoxedFuture<'a, PolicyResult> {
        Box::pin(async move {
            if !ALLOWED_KINDS.contains(&event.kind) {
                return PolicyResult::Reject(format!(
                    "Event kind '{}' is not permitted.",
                    event.kind
                ));
            }

            PolicyResult::Accept
        })
    }
}
