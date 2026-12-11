# n34-relay

A Nostr relay with native [GRASP] support (Git Relays Authorized via
Signed-Nostr Proofs), built on [NostrDevKit] (formerly rust-nostr).

`n34-relay` is both a general-purpose Nostr relay and a Git host. Repository
owners publish signed Nostr events describing their repository and its state,
and the relay serves the corresponding Git repositories over [Git Smart HTTP].
Pushes are authorized by those signed events instead of by a centralized forge.

The relay currently implements [GRASP-01](grasp-docs/01.md) (Core Service
Requirements).

- **License:** AGPL-3.0-or-later (see [`LICENSE`](LICENSE))
- **Source:** <https://git.4rs.nl/awiteb/n34-relay.git>

---

## Table of contents

- [Features](#features)
- [How it works](#how-it-works)
- [Getting started](#getting-started)
- [Configuration](#configuration)
- [GRASP Git server](#grasp-git-server)
- [Plugins](#plugins)
- [Management API (NIP-86)](#management-api-nip-86)
- [Files and directories](#files-and-directories)
- [AI Policy](#ai-policy)
- [License](#license)

---

## Features

### Nostr relay

A NIP-01 relay listening on `/` (WebSocket), storing events in LMDB.

Supported NIPs (advertised via NIP-11):

| NIP | Description |
| --- | --- |
| 1  | Basic protocol                                                 |
| 9  | Event deletion request                                         |
| 13 | Proof of Work                                                  |
| 17 | Private direct messages                                        |
| 40 | Expiration timestamp                                           |
| 42 | Authentication (DMs always; optional read/write, see `nip42`) |
| 50 | Search capability                                              |
| 59 | Gift wrap                                                      |
| 62 | Request to vanish                                              |
| 70 | Protected events                                               |
| 77 | Negentropy sync                                                |

The relay exposes several protocols on the same address; the handler selects
them by request type:

| Request | Purpose |
| --- | --- |
| WebSocket upgrade on `/`                                 | NIP-01 relay                      |
| `GET /` with `Accept: application/nostr+json`            | NIP-11 relay information document |
| `POST /` with `Content-Type: application/nostr+json+rpc` | NIP-86 management API             |
| `GET /` otherwise                                        | HTML homepage                     |
| `OPTIONS`                                                | `204 No Content` (CORS preflight) |

### GRASP-01

- Unauthenticated Git Smart HTTP host at `/<npub>/<repo>.git`.
- Repository announcements create a bare repository automatically.
- Pushes are validated against the latest repository state announcement
  published by the owner or a maintainer.
- Serves `HEAD`, `objects/info/packs`, loose object info, and packfiles.
- CORS enabled for cross-origin, browser-based Git clients.
- NIP-11 advertises `supported_grasps: ["GRASP-01"]`.

### Extensibility

- **Rhai plugins**: drop scripts into `<base_dir>/rhai-plugins` and list them
  in the config.
- **gRPC plugins**: connect external policy services over the protocol in
  [`proto/plugins.proto`](proto/plugins.proto).
- **Built-in policies**: event size limits, pubkey whitelist/blacklist, kind
  whitelist/blacklist, rate limiting, PoW, and NIP-42 auth.

### Management

- [NIP-86] relay management API with [NIP-98] HTTP auth.
- Customizable HTML homepage.
- NIP-11 relay information document.

---

## How it works

A repository owner publishes a **repository announcement** (NIP-34, kind
`30617`) that lists this relay in its `relays` and `clone` tags. The relay
validates the announcement, creates a bare repository, and then accepts a
**repository state announcement** (kind `30618`) describing the `HEAD` and the
branch/tag to commit mappings. After that, ordinary `git push` / `git clone`
work against the Git endpoint, and pushes are checked against the state
announcement.

```mermaid
sequenceDiagram
    participant Owner as Repository owner
    participant Relay as n34-relay
    participant Git as Git client

    Owner->>Relay: Repository announcement (kind 30617)
    Relay->>Relay: Validate and create bare repo
    Owner->>Relay: Repository state (kind 30618)
    Git->>Relay: git clone / git-upload-pack
    Git->>Relay: git push / git-receive-pack
    Relay->>Relay: Compare refs with the latest repo state
    Relay-->>Git: accept or reject each ref
```

---

## Getting started

### Prerequisites

- [Rust](https://rustup.rs) **1.88.0 or newer** (the crate uses edition 2024).
- `git` available at runtime (used to serve repositories; configurable with `grasp.git_path`).
- `protoc` (the protobuf compiler): `build.rs` compiles `proto/plugins.proto`
  with `tonic-prost-build`.

### Build

```sh
cargo build --release
```

The binary is written to `target/release/n34-relay`.

### Run

The relay reads its configuration from `<base_dir>/config.toml`. The base
directory defaults to `/etc/n34-relay` and can be overridden with
`N34_RELAY_BASE_DIR`:

```sh
N34_RELAY_BASE_DIR=/etc/n34-relay ./target/release/n34-relay
```

Logs go to stderr (controlled by `RUST_LOG`, defaulting to errors) and to
`<base_dir>/logs.log` (always at `TRACE`; the file is reset at startup once it
exceeds 5 MB):

```sh
RUST_LOG=info N34_RELAY_BASE_DIR=/etc/n34-relay ./target/release/n34-relay
```

### With Nix

A `flake.nix` provides a development shell with Rust, `protoc`, and supporting
tools. It exports `N34_RELAY_BASE_DIR=relay_base` and `RUST_LOG=debug`:

```sh
nix develop
cargo build --release
./target/release/n34-relay
```

### First run

On startup the relay creates the base directory contents it needs and uses
built-in defaults if no config file exists. At minimum, set `domain` so GRASP
can match repository announcements. The relay rewrites `config.toml` on a clean
shutdown, so changes made through the management API persist.

---

## Configuration

Configuration comes from two sources:

1. `<base_dir>/config.toml` (optional).
2. Environment variables prefixed with `N34_RELAY_`. **Environment variables override the file.**

Array values in environment variables are comma-separated; booleans accept
`yes`/`true` and `no`/`false`. Nested keys use the form
`N34_RELAY_<SECTION>_<KEY>`, for example `N34_RELAY_NET_PORT`,
`N34_RELAY_LMDB_MAP_SIZE`, `N34_RELAY_GRASP_ENABLE`.

### Core options

These are flattened at the top level of `config.toml`.

| Key | Type | Default | Description |
| --- | --- | --- | --- |
| `domain`           | string            | `""`     | Relay host, **without** scheme (e.g. `relay.example.com`). Used to match GRASP `relays`/`clone` tags. Set this. |
| `nip42`            | bool              | `false`  | Require NIP-42 auth for both reads and writes. DMs always use NIP-42.                                           |
| `max_connections`  | int               | none     | Maximum concurrent WebSocket connections.                                                                       |
| `min_pow`          | int               | `0`      | Minimum NIP-13 proof-of-work difficulty for incoming events.                                                    |
| `max_event_size`   | int               | `153600` | Maximum event size in bytes (150 KiB).                                                                          |
| `max_limit`        | int               | `5000`   | Maximum number of events returned per filter.                                                                   |
| `default_limit`    | int               | `500`    | Number of events returned when a filter omits `limit`.                                                          |
| `max_subid_length` | int               | `150`    | Maximum length of a subscription id.                                                                            |
| `whitelist`        | array of npub/hex | `[]`     | Allowed authors. Empty means no restriction.                                                                    |
| `blacklist`        | array of npub/hex | `[]`     | Denied authors.                                                                                                 |
| `admins`           | array of npub/hex | `[]`     | NIP-86 administrators. The **first** entry is the super-admin.                                                  |
| `allowed_kinds`    | array of int      | `[]`     | Allowed event kinds. Empty means no restriction.                                                                |
| `disallowed_kinds` | array of int      | `[]`     | Denied event kinds.                                                                                             |

> **Note:** `domain` is defaulted to an empty string today. GRASP repository
> announcements are rejected when `domain` is empty, so set it in practice.

### `[net]`

| Key | Type | Default | Description |
| --- | --- | --- | --- |
| `ip`   | IP address | `127.0.0.1` | Address to bind.   |
| `port` | int        | `3598`      | Port to listen on. |

### `[lmdb]`

| Key | Type | Default | Description |
| --- | --- | --- | --- |
| `dir`            | path | `<base_dir>/lmdb`                | LMDB database directory.                  |
| `map_size`       | int  | 32 GiB (64-bit) / 4 GiB (32-bit) | Maximum memory-map size in bytes.         |
| `max_readers`    | int  | `126`                            | Maximum concurrent reader slots.          |
| `additional_dbs` | int  | `0`                              | Extra databases beyond the internal ones. |

### `[ratelimit]`

| Key | Type | Default | Description |
| --- | --- | --- | --- |
| `max_queries`       | int | `500` | Maximum number of active queries. |
| `events_per_minute` | int | `120` | Events accepted per minute.       |

### `[nip11]`

Metadata served in the NIP-11 document. Only `name`, `description`, `banner`,
`icon`, `admin`, `contact`, `privacy_policy`, and `terms_of_service` are
configurable; capabilities such as `supported_nips`, `software`, `version`, and
derived limitations are computed automatically.

| Key | Type | Description |
| --- | --- | --- |
| `name`             | string | Relay name.                             |
| `description`      | string | Relay description.                      |
| `banner`           | URL    | Banner image URL.                       |
| `icon`             | URL    | Icon URL.                               |
| `admin`            | pubkey | Administrator public key (npub or hex). |
| `contact`          | string | Alternate contact information.          |
| `privacy_policy`   | URL    | Privacy policy URL.                     |
| `terms_of_service` | URL    | Terms of service URL.                   |

### `[nip11.limitation]`

| Key | Type | Default | Description |
| --- | --- | --- | --- |
| `payment_required` | bool | `false` | Advertise that payment is required. |
| `payments_url`     | URL  | none    | Where payments can be made.         |

### `[plugins]` and `[plugins.rhai]`

| Key | Type | Default | Description |
| --- | --- | --- | --- |
| `plugins.grpc`         | array of URI    | `[]` | gRPC plugin services to connect to.                        |
| `plugins.rhai.workers` | int             | `3`  | Number of Rhai worker threads.                             |
| `plugins.rhai.plugins` | array of string | `[]` | Rhai plugin names (files under `<base_dir>/rhai-plugins`). |

### `[grasp]`

| Key | Type | Default | Description |
| --- | --- | --- | --- |
| `enable`      | bool          | `true`  | Enable the Git server and GRASP policies. |
| `git_path`    | string        | `"git"` | Path to the `git` executable.             |
| `max_reqs`    | int           | none    | Maximum concurrent Git requests.          |
| `req_timeout` | int (seconds) | none    | Timeout for Git requests.                 |

### Example `config.toml`

```toml
domain = "relay.example.com"
nip42 = false
min_pow = 0
max_event_size = 153600
max_limit = 5000
default_limit = 500
max_subid_length = 150

whitelist = []
blacklist = []
admins = ["npub1..."]
allowed_kinds = []
disallowed_kinds = []

[net]
ip = "127.0.0.1"
port = 3598

[lmdb]
dir = "/etc/n34-relay/lmdb"
map_size = 34359738368 # 32 GiB
max_readers = 126
additional_dbs = 0

[ratelimit]
max_queries = 500
events_per_minute = 120

[nip11]
name = "n34-relay"
description = "A GRASP-enabled Nostr relay"
# banner = "https://example.com/banner.png"
# icon = "https://example.com/icon.png"
# admin = "npub1..."
contact = "admin@example.com"
# privacy_policy = "https://example.com/privacy"
# terms_of_service = "https://example.com/terms"

[nip11.limitation]
payment_required = false
# payments_url = "https://example.com/pay"

[grasp]
enable = true
git_path = "git"
# max_reqs = 32
# req_timeout = 60

[plugins]
# grpc = ["http://127.0.0.1:8080"]

[plugins.rhai]
workers = 3
plugins = ["no_kind_one"]
```

### Environment variable examples

```sh
export N34_RELAY_BASE_DIR=/etc/n34-relay
export N34_RELAY_DOMAIN=relay.example.com
export N34_RELAY_NIP42=no
export N34_RELAY_MAX_EVENT_SIZE=153600
export N34_RELAY_WHITELIST=npub1...,npub1...
export N34_RELAY_NET_IP=0.0.0.0
export N34_RELAY_NET_PORT=3598
export N34_RELAY_LMDB_MAP_SIZE=34359738368
export N34_RELAY_RATELIMIT_EVENTS_PER_MINUTE=120
export N34_RELAY_NIP11_NAME=n34-relay
export N34_RELAY_NIP11_LIMITATION_PAYMENT_REQUIRED=no
export N34_RELAY_PLUGINS_GRPC=http://127.0.0.1:8080
export N34_RELAY_RHAI_WORKERS=3
export N34_RELAY_RHAI_PLUGINS=no_kind_one,no_hashtag
export N34_RELAY_GRASP_ENABLE=yes
export N34_RELAY_GRASP_GIT_PATH=git
```

---

## GRASP Git server

### Endpoints

| Method | Path | Purpose |
| --- | --- | --- |
| `GET`  | `/<npub>/<repo>.git/info/refs?service=git-upload-pack`  | Fetch ref advertisement |
| `GET`  | `/<npub>/<repo>.git/info/refs?service=git-receive-pack` | Push ref advertisement  |
| `POST` | `/<npub>/<repo>.git/git-upload-pack`                    | Fetch (`clone`/`fetch`) |
| `POST` | `/<npub>/<repo>.git/git-receive-pack`                   | Push                    |
| `GET`  | `/<npub>/<repo>.git/HEAD`                               | Repository `HEAD` file  |
| `GET`  | `/<npub>/<repo>.git/objects/info/packs`                 | Available packfiles     |
| `GET`  | `/<npub>/<repo>.git/objects/info/{*rest}`               | Loose object metadata   |
| `GET`  | `/<npub>/<repo>.git/objects/pack/{pack}`                | Packfile download       |

Clone and push work with a normal Git client:

```sh
git clone https://relay.example.com/<npub>/<repo>.git
git push  https://relay.example.com/<npub>/<repo>.git <branch>
```

### Repository announcement rules

The relay accepts a repository announcement (`kind 30617`) only if it:

- lists at least one relay in its `relays` tag and at least one URL in its `clone` tag;
- contains exactly one `d` tag;
- has a `d` value of at most 30 characters, using only ASCII letters, digits, `-`, and `_`;
- lists this relay's `domain` in the `relays` tag; and
- lists `<domain>/<npub>/<repo>.git` in the `clone` tag (scheme is ignored when comparing).

Accepted announcements create a bare repository at `<base_dir>/repos/<npub>/<repo>.git`.

### Repository state rules

A repository state announcement (`kind 30618`) is accepted only if:

- it contains exactly one `d` tag (at most 30 characters);
- it contains exactly one `HEAD` tag;
- every `refs/heads/*` and `refs/tags/*` tag points to a valid commit id;
- the `HEAD` branch has a corresponding `refs/heads/<branch>` tag; and
- its author is the repository owner or one of the maintainers listed in the announcement.

Only the repository owner and maintainers may publish state announcements;
pushes are only accepted when the updated refs match that state.

### Push authorization

For each updated ref, the relay looks up the latest accepted repository state
and enforces:

- the ref must exist in the state (unless the push is deleting it);
- a ref that still exists in the state cannot be deleted; and
- the new commit must equal the commit recorded in the state for that ref.

Pushes that violate these rules are reported back to Git as per-ref errors.

---

## Plugins

Plugins enforce additional write and query policy. They come in two priorities:

- **`all`**: the plugin must accept; the first rejection wins.
- **`any`**: at least one plugin must accept (used for alternative allow-lists).

All `all` plugins run first, then the `any` plugins, then external gRPC/Rhai
managers. Built-in policies (event size, pubkey/kind allow/deny lists) run
before external plugins.

### Rhai plugins

Rhai scripts live under `<base_dir>/rhai-plugins/<name>.rhai` and are enabled by
name in `plugins.rhai.plugins`. A script must:

- define a boolean constant `IS_ALL` (`true` = `all` priority, `false` = `any` priority);
- define at least one of:
  - `admit_event(event)`: called for each incoming event;
  - `admit_query(filter)`: called for each incoming filter.

Reject by throwing a string; the string is returned as the rejection reason.

```rhaiscript
// <base_dir>/rhai-plugins/no_kind_one.rhai
const IS_ALL = true;

// `admit_event` and/or `admit_query` are called for each incoming event/filter.
fn admit_query(filter) {
  if filter.get("kinds")?.contains(1) {
    throw "exploring relay notes is not permitted";
  }
}
```

A write plugin can reject events the same way:

```rhaiscript
// Reject any event that contains hashtags.
fn admit_event(event) {
  if event.get("tags")?.some(|tag| !tag.is_empty() && tag[0] == "t") {
    throw "event can't contain hashtags";
  }
}
```

Enable it:

```toml
[plugins.rhai]
workers = 3
plugins = ["no_kind_one"]
```

More examples are in [`examples/`](examples): `no_kind_one.rhai`,
`no_hashtag.rhai`, and the shared `common.rhai` helper module.

### gRPC plugins

Point `plugins.grpc` at one or more services implementing the contract in
[`proto/plugins.proto`](proto/plugins.proto). On startup the relay calls
`GetPlugins` to discover each service's plugins, then calls `RunPlugin` with an
`Event` (write plugins) or `Filter` (query plugins). A plugin rejects by
returning `reject_msg`.

```toml
[plugins]
grpc = ["http://127.0.0.1:8080"]
```

A complete reference service is provided in
[`examples/simple_plugins_grpc.rs`](examples/simple_plugins_grpc.rs):

```sh
cargo run --example simple_plugins_grpc
```

---

## Management API (NIP-86)

The relay exposes [NIP-86] at `/` for requests with `Content-Type:
application/nostr+json+rpc`. Requests are authenticated with [NIP-98] HTTP auth
(kind `27235`) sent as `Authorization: Nostr <base64-encoded-event>`. The auth
event must:

- be signed by a configured admin;
- carry a `u` tag equal to the relay URL, a `method` tag matching the HTTP
  method, and a `payload` tag equal to the SHA-256 hex digest of the request
  body; and
- be no older than 100 seconds.

Requests use a JSON body of the form `{"method": "<name>", "params": [...]}`.

| Method | Params | Description | Super-admin |
| --- | --- | --- | --- |
| `supportedmethods`       | `[]`                | List supported methods    | no      |
| `changerelayname`        | `["name"]`          | Change NIP-11 name        | no      |
| `changerelaydescription` | `["description"]`   | Change NIP-11 description | no      |
| `changerelayicon`        | `["url"]`           | Change NIP-11 icon        | no      |
| `changerelaybanner`      | `["url"]`           | Change NIP-11 banner      | no      |
| `allowpubkey`            | `[pubkey, reason?]` | Add to whitelist          | no      |
| `banpubkey`              | `[pubkey, reason?]` | Add to blacklist          | no      |
| `allowkind`              | `[kind]`            | Add to allowed kinds      | no      |
| `disallowkind`           | `[kind]`            | Add to disallowed kinds   | no      |
| `listallowedpubkeys`     | `[]`                | List whitelist            | no      |
| `listbannedpubkeys`      | `[]`                | List blacklist            | no      |
| `listallowedkinds`       | `[]`                | List allowed kinds        | no      |
| `listdisallowedkinds`    | `[]`                | List disallowed kinds     | no      |
| `addadmin`               | `[pubkey]`          | Add an admin              | **yes** |
| `removeadmin`            | `[pubkey]`          | Remove an admin           | **yes** |
| `listadmins`             | `[]`                | List admins               | **yes** |

Responses are JSON, either `{"result": ...}` or `{"error": "..."}`.

```json
{ "method": "listallowedpubkeys", "params": [] }
```

---

## Files and directories

With the default base directory `/etc/n34-relay`:

```
/etc/n34-relay/
|-- config.toml        # Configuration (rewritten on clean shutdown)
|-- lmdb/              # LMDB event database
|-- logs.log           # TRACE-level log file (reset at startup past 5 MB)
|-- homepage.html      # Optional custom homepage
|-- rhai-plugins/      # Rhai plugin scripts (*.rhai)
`-- repos/             # Bare Git repositories: <npub>/<repo>.git
```

### Homepage

Without a `homepage.html`, the relay serves a built-in landing page. To
customize it, place a file at `<base_dir>/homepage.html`; it is served verbatim
except that `{{VERSION}}` is replaced with the crate version.

---

## AI Policy

See [`AI-POLICY.md`](AI-POLICY.md) for the full contributor policy. In short:

- Maintainers do not use AI to generate code that runs in the relay. AI is only
  used to help write documentation for functions and types (mostly to improve
  it) and tests for maintainer-written code: it reads the codebase, but it does
  not write relay code on the maintainers' behalf.
- Contributors may use AI to write code, making it easier to submit small
  features or fix small bugs. All contributions are reviewed by the maintainers.

---

## License

`n34-relay` is licensed under the **GNU Affero General Public License v3.0 or later**. See
[`LICENSE`](LICENSE) or <https://www.gnu.org/licenses/agpl-3.0>.

The GRASP protocol documents under [`grasp-docs/`](grasp-docs) are licensed under the MIT License
(c) DanConwayDev and are included for reference. The project is built on
[NostrDevKit](https://nostrdevkit.org) (formerly rust-nostr).

[GRASP]: https://gitgrasp.com
[NostrDevKit]: https://nostrdevkit.org
[Git Smart HTTP]: https://github.com/git/git/blob/master/Documentation/gitprotocol-http.adoc
[NIP-86]: https://nips.nostr.com/86
[NIP-98]: https://nips.nostr.com/98
