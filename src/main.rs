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

use std::process::ExitCode;

use tracing::level_filters::LevelFilter;
use tracing_subscriber::{EnvFilter, Layer, layer::SubscriberExt};

/// Relay errors.
mod errors;
/// Relay pathes.
mod pathes;
/// Relay configuration.
mod relay_config;
/// Some useful utils.
mod utils;

use self::{errors::RelayResult, relay_config::RelayConfig};

/// Sets up default logging with two outputs, stderr and a log file.
///
/// Log level for stderr is controlled by `RUST_LOG` environment variable,
/// defaults to `ERROR`. The log file always uses `TRACE` level.
fn setup_logs() -> errors::RelayResult<()> {
    tracing::subscriber::set_global_default(
        tracing_subscriber::registry()
            .with(
                tracing_subscriber::fmt::layer()
                    .with_ansi(true)
                    .with_writer(std::io::stderr)
                    .without_time()
                    .with_filter(EnvFilter::from_default_env()),
            )
            .with(
                tracing_subscriber::fmt::layer()
                    .with_ansi(false)
                    .with_writer(utils::logs_file()?)
                    .with_file(false)
                    .with_line_number(false)
                    .with_filter(LevelFilter::TRACE),
            ),
    )
    .ok();

    Ok(())
}


fn try_main() -> RelayResult<()> {
    setup_logs()?;
    let config = RelayConfig::reload()?;

    tracing::debug!("Running relay with configuration: {config:#?}");

    Ok(())
}

fn main() -> ExitCode {
    if let Err(err) = try_main() {
        eprintln!("{err}");
        return ExitCode::FAILURE;
    }

    tracing::info!("Exited gracefully without any errors");
    ExitCode::SUCCESS
}
