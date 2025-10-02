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

use std::{
    net::SocketAddr,
    sync::{Arc, OnceLock},
};

use axum::{
    extract::{ConnectInfo, FromRequest, Request, State},
    response::{Html, IntoResponse},
};

use crate::{raw_websocket::RawSocketUpgrade, router_state::RouterState, utils};

static HOME_PAGE_CONTENT: OnceLock<String> = OnceLock::new();

/// Handles incoming requests.
///
/// routing them to the landing page, management API, or upgrading to a
/// WebSocket connection for the relay.
pub async fn main_handler(
    State(state): State<Arc<RouterState>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    req: Request,
) -> impl IntoResponse {
    if utils::is_ws_upgrade(req.headers()) {
        match RawSocketUpgrade::from_request(req, &()).await {
            Ok(ws) => handle_ws(state, addr, ws).into_response(),
            Err(err) => {
                (
                    axum::http::StatusCode::BAD_REQUEST,
                    format!("Failed to upgrade the connection: {err}"),
                )
                    .into_response()
            }
        }
    } else {
        Html(
            HOME_PAGE_CONTENT
                .get_or_init(utils::homepage_content)
                .as_str(),
        )
        .into_response()
    }
}


/// Pass the websocket connection to the relay
pub fn handle_ws(
    state: Arc<RouterState>,
    addr: SocketAddr,
    ws: RawSocketUpgrade,
) -> impl IntoResponse {
    ws.on_upgrade(async move |socket| {
        if let Err(err) = state.relay.take_connection(socket, addr).await {
            tracing::error!(addr = %addr, error = %err, "Failed to handle WebSocket connection");
        }
    })
}
