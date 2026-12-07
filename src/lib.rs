//! lemlist API client for Laravel for Rust: team, campaigns and stats, leads, unsubscribes,
//! activities and webhooks.

use std::fmt;
use std::fmt::Write as _;

use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::http::client::{self, PendingRequest};
use serde_json::{Map, Value, json};

/// Package config, read from `LEMLIST_*` env vars.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LemlistConfig {
    /// `LEMLIST_API_KEY`, sent as the basic-auth password (empty user).
    pub api_key: String,
    /// `LEMLIST_BASE_URL`, default `https://api.lemlist.com/api`.
    pub base_url: String,
}

impl Default for LemlistConfig {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            base_url: "https://api.lemlist.com/api".into(),
        }
    }
}

/// A failed call.
#[derive(Debug)]
pub enum LemlistError {
    /// lemlist refused the call: its `message`, `error` or first error title, the HTTP status and
    /// the whole JSON body.
    Api {
        status: u16,
        message: String,
        body: Value,
    },
    Http(client::Error),
}

impl fmt::Display for LemlistError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Api { message, .. } => f.write_str(message),
            Self::Http(error) => write!(f, "lemlist request failed: {error}"),
        }
    }
}

impl std::error::Error for LemlistError {}

pub type Result<T> = std::result::Result<T, LemlistError>;

/// Paging; `None` fields aren't sent.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Page {
    pub offset: Option<u32>,
    pub limit: Option<u32>,
}

impl Page {
    fn query(self) -> Vec<(&'static str, String)> {
        [("offset", self.offset), ("limit", self.limit)]
            .into_iter()
            .filter_map(|(k, v)| Some((k, v?.to_string())))
            .collect()
    }
}

/// A lead's details for [`Leads::add`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lead {
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub company_name: Option<String>,
}

/// Percent-encodes an email for a path segment.
fn encode(value: &str) -> String {
    value.bytes().fold(String::new(), |mut out, b| {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(char::from(b));
        } else {
            let _ = write!(out, "%{b:02X}");
        }
        out
    })
}

/// lemlist API client.
#[derive(Debug, Clone, Default)]
pub struct Lemlist {
    config: LemlistConfig,
}

#[allow(clippy::missing_errors_doc)]
impl Lemlist {
    #[must_use]
    pub fn new(config: LemlistConfig) -> Self {
        Self { config }
    }

    async fn send(&self, request: impl FnOnce(PendingRequest) -> PendingRequest) -> Result<Value> {
        let pending = PendingRequest::new()
            .base_url(self.config.base_url.trim_end_matches('/'))
            .basic_auth("", &self.config.api_key)
            .accept_json();
        let response = request(pending).send().await.map_err(LemlistError::Http)?;
        let body: Value = response.json().unwrap_or(Value::Null);
        if response.failed() {
            let status = response.status().as_u16();
            let message = body["message"]
                .as_str()
                .or_else(|| body["error"].as_str())
                .or_else(|| body["errors"][0]["title"].as_str())
                .map_or_else(
                    || format!("Lemlist API error (HTTP {status})."),
                    str::to_owned,
                );
            return Err(LemlistError::Api {
                status,
                message,
                body,
            });
        }
        Ok(body)
    }

    pub async fn get(&self, path: &str, query: Vec<(&str, String)>) -> Result<Value> {
        self.send(|r| r.get(path).query(query)).await
    }

    pub async fn post(&self, path: &str, body: Value) -> Result<Value> {
        self.send(|r| r.post(path).json(body)).await
    }

    pub async fn delete(&self, path: &str) -> Result<Value> {
        self.send(|r| r.delete(path)).await
    }

    pub async fn team(&self) -> Result<Value> {
        self.get("/team", Vec::new()).await
    }

    #[must_use]
    pub const fn campaigns(&self) -> Campaigns<'_> {
        Campaigns(self)
    }

    #[must_use]
    pub const fn leads(&self) -> Leads<'_> {
        Leads(self)
    }

    pub async fn unsubscribes(&self, page: Page) -> Result<Value> {
        self.get("/unsubscribes", page.query()).await
    }

    pub async fn unsubscribe(&self, email: &str) -> Result<Value> {
        self.post(&format!("/unsubscribes/{}", encode(email)), json!({}))
            .await
    }

    pub async fn resubscribe(&self, email: &str) -> Result<Value> {
        self.delete(&format!("/unsubscribes/{}", encode(email)))
            .await
    }

    /// Activities, optionally for one campaign and of one type (`emailsSent`, `emailsOpened`...).
    pub async fn activities(
        &self,
        campaign_id: Option<&str>,
        kind: Option<&str>,
        page: Page,
    ) -> Result<Value> {
        let mut query: Vec<(&str, String)> = [("campaignId", campaign_id), ("type", kind)]
            .into_iter()
            .filter_map(|(k, v)| Some((k, v?.to_owned())))
            .collect();
        query.extend(page.query());
        self.get("/activities", query).await
    }

    pub async fn webhooks(&self) -> Result<Value> {
        self.get("/hooks", Vec::new()).await
    }

    pub async fn create_webhook(&self, target_url: &str, event: &str) -> Result<Value> {
        self.post("/hooks", json!({ "targetUrl": target_url, "event": event }))
            .await
    }

    pub async fn delete_webhook(&self, id: &str) -> Result<Value> {
        self.delete(&format!("/hooks/{id}")).await
    }
}

/// Campaigns.
pub struct Campaigns<'a>(&'a Lemlist);

#[allow(clippy::missing_errors_doc)]
impl Campaigns<'_> {
    pub async fn list(&self, page: Page) -> Result<Value> {
        self.0.get("/campaigns", page.query()).await
    }

    pub async fn get(&self, id: &str) -> Result<Value> {
        self.0.get(&format!("/campaigns/{id}"), Vec::new()).await
    }

    pub async fn stats(&self, id: &str) -> Result<Value> {
        self.0
            .get(&format!("/campaigns/{id}/stats"), Vec::new())
            .await
    }

    pub async fn export(&self, id: &str) -> Result<Value> {
        self.0
            .get(&format!("/campaigns/{id}/export"), Vec::new())
            .await
    }
}

/// Leads of a campaign, by email.
pub struct Leads<'a>(&'a Lemlist);

#[allow(clippy::missing_errors_doc)]
impl Leads<'_> {
    pub async fn list(&self, campaign_id: &str, page: Page) -> Result<Value> {
        self.0
            .get(&format!("/campaigns/{campaign_id}/leads"), page.query())
            .await
    }

    pub async fn get(&self, campaign_id: &str, email: &str) -> Result<Value> {
        self.0
            .get(
                &format!("/campaigns/{campaign_id}/leads/{}", encode(email)),
                Vec::new(),
            )
            .await
    }

    pub async fn add(&self, campaign_id: &str, email: &str, lead: &Lead) -> Result<Value> {
        let mut body = Map::new();
        for (key, value) in [
            ("firstName", &lead.first_name),
            ("lastName", &lead.last_name),
            ("companyName", &lead.company_name),
        ] {
            if let Some(value) = value {
                body.insert(key.into(), json!(value));
            }
        }
        self.0
            .post(
                &format!("/campaigns/{campaign_id}/leads/{}", encode(email)),
                Value::Object(body),
            )
            .await
    }

    pub async fn delete(&self, campaign_id: &str, email: &str) -> Result<Value> {
        self.0
            .delete(&format!("/campaigns/{campaign_id}/leads/{}", encode(email)))
            .await
    }
}

/// Reads `LEMLIST_*` and registers a shared [`Lemlist`] (`Inject<Lemlist>`).
pub struct LemlistServiceProvider;

impl ServiceProvider for LemlistServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        let defaults = LemlistConfig::default();
        config.set(LemlistConfig {
            api_key: env.get("LEMLIST_API_KEY").unwrap_or_default(),
            base_url: env
                .get::<String>("LEMLIST_BASE_URL")
                .filter(|v| !v.is_empty())
                .unwrap_or(defaults.base_url),
        });
    }

    fn register(&self, app: &mut Registrar) {
        let config = app.config().section::<LemlistConfig>().clone();
        app.instance(Lemlist::new(config));
    }
}
