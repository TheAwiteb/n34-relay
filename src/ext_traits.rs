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

/// Extension trait for managing a shared list of things
#[easy_ext::ext(RwlockVecExt)]
pub impl<T: PartialEq> Arc<RwLock<Vec<T>>> {
    /// Construct a new instance
    fn new_empty() -> Self {
        Arc::new(RwLock::new(Vec::new()))
    }

    /// Check if the list is empty
    fn is_empty(&self) -> bool {
        self.read().is_empty()
    }

    /// Checks if the given value exists in the list
    fn contains(&self, val: &T) -> bool {
        self.read().contains(val)
    }

    /// Returns `true` if the giveing value is the first value in the list
    fn is_first(&self, value: &T) -> bool {
        self.read()
            .first()
            .is_some_and(|first_value| first_value == value)
    }
}
