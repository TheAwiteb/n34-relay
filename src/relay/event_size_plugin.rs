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

use nostr::{event::Event, util::BoxedFuture};
use nostr_relay_builder::builder::{PolicyResult, WritePolicy};

/// A plugin to check the event size.
#[derive(Debug)]
pub struct EventSizePlugin(pub usize);

impl WritePolicy for EventSizePlugin {
    fn admit_event<'a>(
        &'a self,
        event: &'a Event,
        _: &'a SocketAddr,
    ) -> BoxedFuture<'a, PolicyResult> {
        Box::pin(async move {
            let tag_sizes: Option<usize> = event.tags.iter().try_fold(0usize, |acc, tag| {
                acc.checked_add(
                    tag.as_slice()
                        .iter()
                        .try_fold(0usize, |acc, v| acc.checked_add(v.len()))?,
                )
            });

            let total_size = tag_sizes.and_then(|ts| ts.checked_add(event.content.len()));

            match total_size {
                Some(size) if size > self.0 => {
                    PolicyResult::Reject(format!(
                        "event size {} is larger than maximum allowed {}",
                        size, self.0
                    ))
                }
                Some(_) => PolicyResult::Accept,
                None => PolicyResult::Reject("the event size calculation overflowed".to_string()),
            }
        })
    }
}
