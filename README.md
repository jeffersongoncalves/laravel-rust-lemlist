![Laravel Rust lemlist](banners/laravel-rust-lemlist.png)

# Laravel Rust lemlist

[![Release](https://img.shields.io/github/v/release/jeffersongoncalves/laravel-rust-lemlist?style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-lemlist/releases)
[![Tests](https://img.shields.io/github/actions/workflow/status/jeffersongoncalves/laravel-rust-lemlist/tests.yml?branch=main&label=tests&style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-lemlist/actions/workflows/tests.yml)
[![License](https://img.shields.io/github/license/jeffersongoncalves/laravel-rust-lemlist?style=flat-square)](LICENSE.md)

[lemlist](https://www.lemlist.com/) API client for [Laravel for Rust](https://laravel.com/rust): team, campaigns (stats, export), leads, unsubscribes, activities and webhooks.

Rust port of [jeffersongoncalves/laravel-lemlist](https://github.com/jeffersongoncalves/laravel-lemlist). Unsubscribes, activities and webhooks sit on the client (`unsubscribe`, `activities`, `create_webhook`).

> Laravel for Rust is in beta (0.x). This crate follows it and may break with it until 1.0.

## Installation

```toml
[dependencies]
laravel-rust-lemlist = { git = "https://github.com/jeffersongoncalves/laravel-rust-lemlist" }
```

```rust
providers.add(laravel_rust_lemlist::LemlistServiceProvider);
```

| Env | Default | |
|---|---|---|
| `LEMLIST_API_KEY` | empty | Basic-auth password (empty user) |
| `LEMLIST_BASE_URL` | `https://api.lemlist.com/api` | |

## Usage

```rust
use laravel::container::Inject;
use laravel_rust_lemlist::{Lead, Lemlist, Page};

async fn outreach(lemlist: Inject<Lemlist>) -> laravel::Result<()> {
    lemlist
        .leads()
        .add("cam_123", "ann@acme.com", &Lead { first_name: Some("Ann".into()), company_name: Some("Acme".into()), ..Lead::default() })
        .await?;
    let stats = lemlist.campaigns().stats("cam_123").await?;
    let opens = lemlist.activities(Some("cam_123"), Some("emailsOpened"), Page::default()).await?;
    lemlist.create_webhook("https://example.com/lemlist", "emailsReplied").await?;
    Ok(())
}
```

| Call | |
|---|---|
| `team()` | |
| `campaigns()` | `list(page)`, `get(id)`, `stats(id)`, `export(id)` |
| `leads()` | `list(campaign, page)`, `get(campaign, email)`, `add(campaign, email, &Lead)`, `delete(campaign, email)` |
| `unsubscribes(page)`, `unsubscribe(email)`, `resubscribe(email)` | |
| `activities(campaign, type, page)` | |
| `webhooks()`, `create_webhook(url, event)`, `delete_webhook(id)` | |

Emails are percent-encoded in paths. Every call returns the API's JSON as `serde_json::Value`; `get/post/delete` reach any other endpoint.

## Errors

`Result<Value, LemlistError>`: `Api { status, message, body }`, `Http(..)`.

## Testing

```bash
cargo test
```

## License

The MIT License (MIT). See [LICENSE](LICENSE.md).
