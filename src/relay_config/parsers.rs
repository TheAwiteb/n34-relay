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

use nostr::{key::PublicKey, nips::nip19::ToBech32};
use serde::{Deserialize, Serialize, Serializer, de};

pub fn vec_npub_ser<S>(pkeys: &[PublicKey], s: S) -> Result<S::Ok, S::Error>
where
    S: Serializer,
{
    pkeys
        .iter()
        .map(|pkey| pkey.to_bech32().expect("Infallible"))
        .collect::<Vec<_>>()
        .serialize(s)
}

pub fn vec_npub_de<'de, D>(deserializer: D) -> Result<Vec<PublicKey>, D::Error>
where
    D: de::Deserializer<'de>,
{
    Vec::<String>::deserialize(deserializer)?
        .into_iter()
        .map(|pkey| {
            PublicKey::parse(&pkey)
                .map_err(|_| de::Error::custom(format!("`{pkey}` is invalid public key")))
        })
        .collect()
}
