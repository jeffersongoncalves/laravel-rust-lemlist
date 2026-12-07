use laravel::config::Env;
use laravel::http::client;
use laravel::testing::prelude::*;
use laravel_rust_lemlist::{Lead, Lemlist, LemlistConfig, LemlistError, Page};
use serde_json::{Value, json};

fn lemlist() -> Lemlist {
    Lemlist::new(LemlistConfig {
        api_key: "key".into(),
        ..LemlistConfig::default()
    })
}

fn app() -> Application {
    Application::configure()
        .replace_env(Env::default())
        .create()
}

#[tokio::test]
async fn calls_the_api() {
    app()
        .scope(async || {
            let http = client::fake().with("*", json!({ "_id": "lea_1" }));
            let lemlist = lemlist();
            lemlist
                .leads()
                .add(
                    "cam_1",
                    "ann+x@acme.com",
                    &Lead {
                        first_name: Some("Ann".into()),
                        ..Lead::default()
                    },
                )
                .await?;
            lemlist
                .activities(
                    Some("cam_1"),
                    None,
                    Page {
                        limit: Some(5),
                        ..Page::default()
                    },
                )
                .await?;
            lemlist.campaigns().stats("cam_1").await?;

            let sent = http.sent();
            assert_eq!(
                sent[0].url(),
                "https://api.lemlist.com/api/campaigns/cam_1/leads/ann%2Bx%40acme.com"
            );
            assert_eq!(sent[0].header("authorization"), Some("Basic OmtleQ=="));
            assert_eq!(
                sent[0].json::<Value>().unwrap(),
                json!({ "firstName": "Ann" })
            );
            assert_eq!(
                sent[1].url(),
                "https://api.lemlist.com/api/activities?campaignId=cam_1&limit=5"
            );
            assert_eq!(
                sent[2].url(),
                "https://api.lemlist.com/api/campaigns/cam_1/stats"
            );
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn reports_errors() {
    app()
        .scope(async || {
            let _http = client::fake().with(
                "*",
                client::response()
                    .status(404)
                    .json(json!({ "message": "Campaign not found" })),
            );
            match lemlist().campaigns().get("nope").await {
                Err(LemlistError::Api {
                    status, message, ..
                }) => {
                    assert_eq!((status, message.as_str()), (404, "Campaign not found"));
                }
                other => panic!("{other:?}"),
            }
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}
