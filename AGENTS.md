# laravel-rust-channels

Community notification channels for Laravel for Rust (`laravel-rust`, pinned 0.1.x). A Cargo workspace; every crate under `crates/` is published on its own and wraps a popular Rust client crate instead of reimplementing the provider API. Web Push is the exception: it implements RFC 8291 and RFC 8292 on RustCrypto, for the reasons in the README.

- `crates/laravel-telegram-channel` (`teloxide-core`)
- `crates/laravel-discord-channel` (`serenity` or `twilight-http`)
- `crates/laravel-fcm-channel` (`gcp_auth` + FCM HTTP v1)
- `crates/laravel-webpush-channel` (RustCrypto `p256`, `aes-gcm`, `hkdf`, `sha2`)

## Read before writing code

- Framework docs for the installed version: `~/.cargo/registry/src/index.crates.io-*/laravel-rust-<version>/docs/`. Start with `packages.md`, `notifications.md` (Package channels), `slack.md`, `configuration.md`, `queues.md`, `testing.md`.
- Never guess a framework API from PHP Laravel or from another Rust framework. Read the docs, then the framework source.

## Skills

Load a skill before the work it covers, not after. They live in `.agents/skills/`.

| When | Skill |
|---|---|
| Any Rust code | `rust-modern` |
| Anything `pub`, an error type, rustdoc | `rust-library-api` |
| `async`, locks, timeouts, retries, outbound calls | `rust-async-library` |
| Tests | `rust-library-testing` |
| `Cargo.toml`, dependencies, features, lints | `rust-crate-packaging` |
| Before reporting work as done | `rust-senior-review` |
| General Rust reference | `rust-best-practices` |
| Framework APIs | `writing-laravel-rust-apps`, `queues-and-workflows`, `testing-laravel-rust-apps` |

The Rust skills are maintained in one place and synced here. Do not edit them in this repository. Raise a disagreement in your handoff.

## Shape: it should feel like a first-party Laravel package

- One service provider per crate; configuration through env-backed `#[derive(Section)]` structs with sensible defaults.
- Each channel reads like the framework's own Slack channel: a `#[notification::channel]`, a typed message builder, a route type for the notifiable, and a `check` hook that rejects messages the provider would refuse.
- Small, expressive public API with domain names. Hide internals behind `pub(crate)`; do not leak the wrapped crate's types unless that is the point (e.g. an escape hatch).
- Match the framework's own style: read sibling framework crates (e.g. `laravel-rust-http`, `laravel-rust-notifications`) and copy their conventions for errors, builders, testing fakes, and docs.

## Rules specific to this repository

- The minimum Rust version always equals `laravel-rust`'s `rust-version`, currently 1.99. It changes only when `laravel-rust` changes its own.
- Secrets: bot tokens, API keys and webhook URLs never reach logs, error messages or `Debug` output. A provider URL with the token in its path is a secret.
- Each crate wraps a popular client crate instead of reimplementing the provider API, and keeps that crate's types out of its own public signatures.
- Comments only for a non-obvious *why*.
- Each crate ships its guides in `docs/` and an agent skill in `skills/<crate>/`, both listed in its `include`. A change to a public item, a limit, an error, or a variable changes the guide that documents it in the same commit. `lib.rs` includes every guide under `cfg(doctest)`, so the guides' Rust blocks must compile; tag other blocks `shell`, `json`, or `js`.

## Tests

- Assert the exact request each channel sends against a local mock server (`wiremock`), and that `check` rejects invalid messages. Use the framework's notification fakes for app-level tests. Test behavior, not internals. No network calls.

## Done means

1. `sh .agents/skills/rust-crate-packaging/scripts/check.sh` prints `all gates passed`.
2. The `rust-senior-review` pass is done and its findings are in your report.

## Git

Small logical commits. No attribution trailers. Never push or publish. The maintainer does.
