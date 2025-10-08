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

use nostr::key::PublicKey;
use serde::Deserialize;
use strum::VariantNames;

use crate::{
    endpoints::nip86::{errors::ApiResult, params::PubKeyWithReason, responses::Nip86Result},
    router_state::RouterState,
};

type EmptyParams = [u8; 0];

/// The request body of the API
#[derive(Deserialize, VariantNames)]
#[serde(rename_all = "lowercase", tag = "method")]
#[strum(serialize_all = "lowercase")]
#[allow(dead_code)] // `EmptyParams` will never read
pub enum Nip86Request {
    SupportedMethods { params: EmptyParams },
    AllowPubkey { params: PubKeyWithReason },
    BanPubkey { params: PubKeyWithReason },
    ListAllowedPubkeys { params: EmptyParams },
    ListBannedPubkeys { params: EmptyParams },
}

impl Nip86Request {
    /// Processes the request and returns the response.
    pub async fn run(self, state: Arc<RouterState>) -> ApiResult<Nip86Result> {
        match self {
            Nip86Request::SupportedMethods { .. } => {
                Ok(Nip86Result::SupportedMethods(Self::VARIANTS))
            }
            Nip86Request::AllowPubkey { params } => list_key::<true>(state, params.pubkey).await,
            Nip86Request::BanPubkey { params } => list_key::<false>(state, params.pubkey).await,
            Nip86Request::ListAllowedPubkeys { .. } => list_keys::<true>(&state),
            Nip86Request::ListBannedPubkeys { .. } => list_keys::<false>(&state),
        }
    }
}

/// Adds a public key to either the whitelist or blacklist based on the
/// `WHITELIST` flag.
///
/// If `WHITELIST` is `true`, the key is added to the whitelist and removed from
/// the blacklist. If `WHITELIST` is `false`, the key is added to the blacklist
/// and removed from the whitelist.
async fn list_key<const WHITELIST: bool>(
    state: Arc<RouterState>,
    pkey: PublicKey,
) -> ApiResult<Nip86Result> {
    let (mut add_to, mut remove_from) = if WHITELIST {
        (
            state.config.relay.whitelist.write(),
            state.config.relay.blacklist.write(),
        )
    } else {
        (
            state.config.relay.blacklist.write(),
            state.config.relay.whitelist.write(),
        )
    };

    if !add_to.contains(&pkey) {
        add_to.push(pkey);
    }

    if remove_from.contains(&pkey) {
        remove_from.retain(|p| p != &pkey)
    }

    Ok(Nip86Result::True)
}

/// List public keys. Whitelist or blacklist
fn list_keys<const WHITELIST: bool>(state: &RouterState) -> ApiResult<Nip86Result> {
    Ok(Nip86Result::PublicKeysAndReason(
        if WHITELIST {
            state.config.relay.whitelist.as_ref()
        } else {
            state.config.relay.blacklist.as_ref()
        }
        .read()
        .iter()
        .copied()
        .map(PubKeyWithReason::from)
        .collect(),
    ))
}
