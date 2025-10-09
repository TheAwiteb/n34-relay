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

use parking_lot::RwLock;
use serde::Deserialize;
use strum::VariantNames;

use crate::{
    endpoints::nip86::{
        errors::ApiResult,
        params::{KindParam, PubKeyWithReason},
        responses::Nip86Result,
    },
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
    AllowKind { params: KindParam },
    BanPubkey { params: PubKeyWithReason },
    DisallowKind { params: KindParam },
    ListAllowedPubkeys { params: EmptyParams },
    ListBannedPubkeys { params: EmptyParams },
    ListAllowedKinds { params: EmptyParams },
    ListDisallowedKinds { params: EmptyParams },
}

impl Nip86Request {
    /// Processes the request and returns the response.
    pub async fn run(self, state: Arc<RouterState>) -> ApiResult<Nip86Result> {
        match self {
            Nip86Request::SupportedMethods { .. } => {
                Ok(Nip86Result::SupportedMethods(Self::VARIANTS))
            }
            Nip86Request::AllowPubkey { params } => {
                list_value(
                    Arc::clone(&state.config.relay.whitelist),
                    Arc::clone(&state.config.relay.blacklist),
                    params.pubkey,
                )
            }
            Nip86Request::BanPubkey { params } => {
                list_value(
                    Arc::clone(&state.config.relay.blacklist),
                    Arc::clone(&state.config.relay.whitelist),
                    params.pubkey,
                )
            }
            Nip86Request::AllowKind { params } => {
                list_value(
                    Arc::clone(&state.config.relay.allowed_kinds),
                    Arc::clone(&state.config.relay.disallowed_kinds),
                    params.kind,
                )
            }
            Nip86Request::DisallowKind { params } => {
                list_value(
                    Arc::clone(&state.config.relay.disallowed_kinds),
                    Arc::clone(&state.config.relay.allowed_kinds),
                    params.kind,
                )
            }
            Nip86Request::ListAllowedPubkeys { .. } => {
                list_values(Arc::clone(&state.config.relay.whitelist), |pkeys| {
                    Nip86Result::PublicKeysAndReason(
                        pkeys.into_iter().map(PubKeyWithReason::from).collect(),
                    )
                })
            }
            Nip86Request::ListBannedPubkeys { .. } => {
                list_values(Arc::clone(&state.config.relay.blacklist), |pkeys| {
                    Nip86Result::PublicKeysAndReason(
                        pkeys.into_iter().map(PubKeyWithReason::from).collect(),
                    )
                })
            }
            Nip86Request::ListAllowedKinds { .. } => {
                list_values(
                    Arc::clone(&state.config.relay.allowed_kinds),
                    Nip86Result::Kinds,
                )
            }
            Nip86Request::ListDisallowedKinds { .. } => {
                list_values(
                    Arc::clone(&state.config.relay.disallowed_kinds),
                    Nip86Result::Kinds,
                )
            }
        }
    }

    /// Checks if the request can only be performed by the super admin (the
    /// first admin in the list).
    #[inline]
    pub fn only_superadmin(&self) -> bool {
        false
    }
}

/// Adds a value to either the whitelist or blacklist, perhaps :).
fn list_value<T: PartialEq>(
    add_to: Arc<RwLock<Vec<T>>>,
    remove_from: Arc<RwLock<Vec<T>>>,
    value: T,
) -> ApiResult<Nip86Result> {
    let mut add_to_lock = add_to.write();
    let mut remove_from_lock = remove_from.write();

    if remove_from_lock.contains(&value) {
        remove_from_lock.retain(|p| p != &value)
    }

    if !add_to_lock.contains(&value) {
        add_to_lock.push(value);
    }

    Ok(Nip86Result::True)
}

/// List values. Whitelist or blacklist, perhaps :)
fn list_values<T: Copy>(
    list_from: Arc<RwLock<Vec<T>>>,
    result_fn: impl FnOnce(Vec<T>) -> Nip86Result,
) -> ApiResult<Nip86Result> {
    Ok(result_fn(list_from.read().iter().copied().collect()))
}
