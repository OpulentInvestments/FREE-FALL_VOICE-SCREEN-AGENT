use std::{net::SocketAddr, time::Duration};

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    time::timeout,
};
use tokio_tungstenite::{
    accept_hdr_async,
    tungstenite::{
        Message,
        handshake::server::{Request, Response},
    },
};
use url::Url;
use xenode_desktop_core::{
    ErrorCode,
    account::{Office, base_url, fingerprint, http_client, loopback_url, web_url},
    generation::{self, ModelProvider},
    usage::UsageStore,
    voice::{self, VoiceProvider, mulaw},
};

async fn http_server(replies: Vec<String>) -> (Url, tokio::task::JoinHandle<Vec<(String, Value)>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = listener_url(listener.local_addr().unwrap());
    let task = tokio::spawn(async move {
        let mut requests = Vec::new();
        for reply in replies {
            let (mut socket, _) = timeout(Duration::from_secs(6), listener.accept())
                .await
                .unwrap()
                .unwrap();
            let (head, body) = read_request(&mut socket).await;
            let body = if body.is_empty() {
                Value::Null
            } else {
                serde_json::from_slice(&body).unwrap()
            };
            requests.push((head, body));
            socket.write_all(reply.as_bytes()).await.unwrap();
        }
        requests
    });
    (base, task)
}

fn listener_url(address: SocketAddr) -> Url {
    base_url(&format!("http://{address}")).unwrap()
}

async fn read_request(socket: &mut TcpStream) -> (String, Vec<u8>) {
    let mut request = Vec::new();
    let end = loop {
        let mut bytes = [0; 4096];
        let count = socket.read(&mut bytes).await.unwrap();
        assert!(count > 0);
        request.extend_from_slice(&bytes[..count]);
        if let Some(offset) = request.windows(4).position(|part| part == b"\r\n\r\n") {
            break offset + 4;
        }
    };
    let head = String::from_utf8(request[..end].to_vec()).unwrap();
    let count = head
        .lines()
        .find_map(|line| {
            line.to_ascii_lowercase()
                .strip_prefix("content-length:")
                .and_then(|size| size.trim().parse::<usize>().ok())
        })
        .unwrap_or(0);
    while request.len() < end + count {
        let mut data = [0; 4096];
        let read = socket.read(&mut data).await.unwrap();
        assert!(read > 0);
        request.extend_from_slice(&data[..read]);
    }
    (head, request[end..end + count].to_vec())
}

fn reply(status: &str, content_type: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

fn json_reply(status: &str, body: Value) -> String {
    reply(status, "application/json", &body.to_string())
}

#[tokio::test]
async fn device_link_plan_billing_and_revocation_match_the_existing_routes() {
    let (base, received) = http_server(vec![
        json_reply("200 OK", json!({ "code": "ABCD1234", "url": "https://accounts.example/freefall?code=ABCD1234", "expiresAt": "2026-12-28T00:00:00Z" })),
        json_reply("401 Unauthorized", json!({ "code": "not_connected", "error": "Connect the device." })),
        json_reply("200 OK", json!({
            "name": "Fixture User", "email": "f***@example.com", "unlimited": false, "left": -12.5,
            "grants": [{ "source": "trial", "credits": 250, "left": 0, "expiresAt": null }],
            "plan": { "name": "Starter", "status": "active", "until": null, "ends": false },
            "usage": {
                "today": { "speechSeconds": 60, "aiRequests": 1, "credits": 1.5 },
                "month": { "speechSeconds": 90, "aiRequests": 4, "credits": 10.5 }
            },
            "plans": [{ "slug": "starter", "name": "Starter", "pricePaise": 29900, "credits": 1700 }],
            "packs": [{ "slug": "small", "name": "600 extra credits", "pricePaise": 9900, "credits": 600 }]
        })),
        json_reply("200 OK", json!({ "url": "https://rzp.io/rzp/fixture" })),
        json_reply("200 OK", json!({ "url": "https://rzp.io/i/fixture" })),
        json_reply("200 OK", json!({ "credits": 25 })),
        json_reply("200 OK", json!({ "until": null })),
        json_reply("200 OK", json!({ "ok": true })),
    ]).await;
    let office = Office::new(http_client().unwrap(), base);
    let link = office
        .link("synthetic-machine", "Fixture Device")
        .await
        .unwrap();
    assert_eq!(link.code, "ABCD1234");
    assert_eq!(link.secret.len(), 47);
    assert!(link.secret.starts_with("ffk_"));
    assert_eq!(
        office.account(&link.secret).await.err().unwrap().code,
        ErrorCode::NotConnected
    );
    let account = office.account(&link.secret).await.unwrap();
    assert_eq!(account.left, -12.5);
    assert_eq!(account.packs[0].price_paise, 9900);
    assert_eq!(account.usage.month.ai_requests, 4);
    assert_eq!(
        office
            .checkout(&link.secret, true, "starter")
            .await
            .unwrap()
            .host_str(),
        Some("rzp.io")
    );
    office.checkout(&link.secret, false, "small").await.unwrap();
    office.redeem(&link.secret, "  TEST  ").await.unwrap();
    office.cancel(&link.secret).await.unwrap();
    office.disconnect(&link.secret).await.unwrap();
    let requests = received.await.unwrap();
    assert!(!requests[0].0.to_lowercase().contains("authorization:"));
    assert_eq!(
        requests[0].1,
        json!({
            "keyHash": fingerprint(&link.secret), "pcHash": fingerprint("freefall synthetic-machine"), "name": "Fixture Device",
        })
    );
    for (request, route) in requests.iter().zip([
        "POST /api/freefall/link",
        "GET /api/freefall/account",
        "GET /api/freefall/account",
        "POST /api/freefall/subscribe",
        "POST /api/freefall/topup",
        "POST /api/freefall/redeem",
        "POST /api/freefall/cancel",
        "DELETE /api/freefall/account",
    ]) {
        assert!(request.0.starts_with(route));
    }
    assert!(
        requests[1]
            .0
            .contains(&format!("authorization: Bearer {}", link.secret))
    );
    assert_eq!(requests[3].1, json!({ "plan": "starter" }));
    assert_eq!(requests[4].1, json!({ "pack": "small" }));
    assert_eq!(requests[5].1, json!({ "code": "TEST" }));
}

#[tokio::test]
async fn firework_stream_returns_only_completed_text_and_usage() {
    let events = concat!(
        "data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"private reasoning\",\"content\":\"<thi\"}}]}\r\n\r\n",
        "data: {\"choices\":[{\"delta\":{\"content\":\"nk>hidden</think> Hello \"}}]}\n\n",
        "data: {\"choices\":[{\"delta\":{\"content\":\"தமிழ்\"},\"finish_reason\":\"stop\"}]}\n\n",
        "data: {\"choices\":[],\"usage\":{\"prompt_tokens\":100,\"completion_tokens\":20,\"prompt_tokens_details\":{\"cached_tokens\":50}}}\n\n",
        "data: [DONE]\n\n",
    );
    let (base, requests) = http_server(vec![reply("200 OK", "text/event-stream", events)]).await;
    let mut visible = String::new();
    let answer = generation::ask_with_progress(
        &http_client().unwrap(),
        &base,
        ModelProvider::Plan,
        "fixture",
        "Hello",
        |text| visible.push_str(text),
    )
    .await
    .unwrap();
    assert_eq!(answer.text, "Hello தமிழ்");
    assert!(!visible.is_empty());
    assert!(answer.text.starts_with(visible.trim_end()));
    assert_eq!(answer.tokens.completion_tokens, 20);
    assert!(
        (answer.tokens.estimated_credits(ModelProvider::Fireworks) - 0.017685).abs() < 0.000001
    );
    let requests = requests.await.unwrap();
    assert!(
        requests[0]
            .0
            .starts_with("POST /inference/v1/chat/completions")
    );
    assert_eq!(requests[0].1["model"], ModelProvider::Fireworks.model());
    assert_eq!(requests[0].1["reasoning_effort"], "none");
    assert_eq!(
        requests[0].1["prompt_cache_key"].as_str().unwrap().len(),
        32
    );
}

#[tokio::test]
async fn generation_reports_provider_cutoffs_and_gateway_credit_refusal() {
    let (base, requests) = http_server(vec![
        json_reply("200 OK", json!({ "choices": [{ "message": { "content": "truncated" }, "finish_reason": "length" }] })),
        json_reply("402 Payment Required", json!({ "code": "credits", "error": "The credits are used up." })),
    ]).await;
    let http = http_client().unwrap();
    assert_eq!(
        generation::ask(&http, &base, ModelProvider::Deepseek, "fixture", "Hi")
            .await
            .err()
            .unwrap()
            .code,
        ErrorCode::Unavailable
    );
    assert_eq!(
        generation::ask(&http, &base, ModelProvider::Plan, "fixture", "Hi")
            .await
            .err()
            .unwrap()
            .code,
        ErrorCode::Credits
    );
    let requests = requests.await.unwrap();
    assert!(requests[0].0.starts_with("POST /chat/completions"));
    assert_eq!(requests[0].1["stream_options"]["include_usage"], true);
}

#[tokio::test]
async fn sarvam_manual_endpointing_works_directly_and_through_the_gateway() {
    for provider in [VoiceProvider::Sarvam, VoiceProvider::Plan] {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = listener_url(listener.local_addr().unwrap());
        let paid = matches!(provider, VoiceProvider::Plan);
        let fixture = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let mut websocket =
                accept_hdr_async(stream, |request: &Request, response: Response| {
                    assert!(
                        request
                            .uri()
                            .query()
                            .unwrap()
                            .contains("language_code=ta-IN")
                    );
                    if paid {
                        assert_eq!(request.uri().path(), "/speech");
                        assert_eq!(request.headers()["authorization"], "Bearer fixture");
                    } else {
                        assert_eq!(request.uri().path(), "/speech-to-text-realtime/ws");
                        assert!(
                            request
                                .uri()
                                .query()
                                .unwrap()
                                .contains("endpointing=manual")
                        );
                        assert_eq!(request.headers()["api-subscription-key"], "fixture");
                    }
                    Ok(response)
                })
                .await
                .unwrap();
            websocket
                .send(Message::text(r#"{"event":"session.begin"}"#))
                .await
                .unwrap();
            let start = websocket
                .next()
                .await
                .unwrap()
                .unwrap()
                .into_text()
                .unwrap();
            assert_eq!(&*start, r#"{"event":"speech_start"}"#);
            let audio = websocket.next().await.unwrap().unwrap().into_data();
            assert_eq!(audio.len(), 3200);
            assert!(audio.iter().all(|value| *value == mulaw(250)));
            let end = websocket
                .next()
                .await
                .unwrap()
                .unwrap()
                .into_text()
                .unwrap();
            assert_eq!(&*end, r#"{"event":"speech_end"}"#);
            websocket
                .send(Message::text(
                    r#"{"event":"transcript.partial","utterance_idx":0,"text":"Partial"}"#,
                ))
                .await
                .unwrap();
            websocket
                .send(Message::text(
                    r#"{"event":"transcript.final","utterance_idx":0,"text":"தமிழ்"}"#,
                ))
                .await
                .unwrap();
        });
        let result = voice::transcribe(&base, provider, "fixture", "ta", &[250; 3200])
            .await
            .unwrap();
        assert_eq!(result, "தமிழ்");
        fixture.await.unwrap();
    }
    assert_eq!(mulaw(0), 255);
    assert_eq!(mulaw(i16::MAX), 128);
    assert_eq!(mulaw(i16::MIN), 0);
}

#[test]
fn unsafe_destinations_are_rejected_and_local_usage_stays_in_the_profile() {
    assert!(base_url("http://example.com").is_err());
    assert!(base_url("https://user:pass@example.com").is_err());
    assert!(base_url("https://example.com?key=unexpected").is_err());
    assert!(web_url("javascript:alert(1)").is_err());
    assert!(web_url("https://rzp.io/i/fixture").is_ok());
    assert!(
        base_url("http://localhost:8787")
            .unwrap()
            .as_str()
            .starts_with("http://127.0.0.1:8787")
    );
    let root = tempfile::tempdir().unwrap();
    let usage = UsageStore(root.path().join("usage.sqlite"));
    assert_eq!(usage.periods().unwrap().today.ai_requests, 0);
    usage.record(12.5, 0, 0.1).unwrap();
    usage.record(0.0, 2, 0.25).unwrap();
    let totals = usage.periods().unwrap();
    assert_eq!(totals.today.ai_requests, 2);
    assert_eq!(totals.month.speech_seconds, 12.5);
    assert!((totals.today.credits - 0.35).abs() < 0.00001);
}

#[test]
fn legacy_daily_and_monthly_usage_snapshots_are_additive_and_import_once() {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("desk-settings.json");
    let clock = rusqlite::Connection::open_in_memory().unwrap();
    let date: String = clock
        .query_row("SELECT date('now', 'localtime')", [], |row| row.get(0))
        .unwrap();
    let old = json!({
        "cloud_usage": {
            "daily": { "date": date, "speech": 45, "requests": 4.0, "credits": 2.5 },
            "monthly": { "date": &date[..7], "speech": 650, "requests": 40, "credits": 25 }
        }
    })
    .to_string();
    std::fs::write(&file, &old).unwrap();
    let usage = UsageStore(root.path().join("usage.sqlite"));
    usage.record(5.0, 1, 0.5).unwrap();
    usage.import_legacy(&file).unwrap();
    usage.import_legacy(&file).unwrap();
    let totals = usage.periods().unwrap();
    assert_eq!(totals.today.ai_requests, 5);
    assert_eq!(totals.month.ai_requests, 41);
    assert_eq!(totals.today.speech_seconds, 50.0);
    assert_eq!(totals.month.credits, 25.5);
    assert_eq!(std::fs::read_to_string(file).unwrap(), old);
}

#[tokio::test]
async fn local_whisper_posts_mono_wav_only_to_the_configured_loopback() {
    assert!(loopback_url("http://localhost:8178/v1").is_err());
    assert!(loopback_url("http://192.168.1.10:8178/v1").is_err());
    assert!(loopback_url("http://[::1]:8178/v1").is_ok());
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = listener_url(listener.local_addr().unwrap())
        .join("v1")
        .unwrap();
    let fixture = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let (head, body) = read_request(&mut stream).await;
        assert!(head.starts_with("POST /v1/audio/transcriptions"));
        assert!(head.contains("multipart/form-data; boundary="));
        assert!(!head.to_ascii_lowercase().contains("authorization:"));
        assert!(body.windows(9).any(|part| part == b"audio.wav"));
        let start = body.windows(4).position(|part| part == b"RIFF").unwrap();
        assert_eq!(&body[start + 8..start + 12], b"WAVE");
        assert_eq!(
            u32::from_le_bytes(body[start + 24..start + 28].try_into().unwrap()),
            16000
        );
        stream
            .write_all(json_reply("200 OK", json!({ "text": "local transcript" })).as_bytes())
            .await
            .unwrap();
    });
    let transcript = voice::transcribe_local(&base, "auto", &[0; 3200])
        .await
        .unwrap();
    assert_eq!(transcript, "local transcript");
    fixture.await.unwrap();
}

#[tokio::test]
async fn local_model_uses_the_configured_id_and_sends_no_cloud_credentials() {
    let (base, requests) = http_server(vec![json_reply(
        "200 OK",
        json!({
            "choices": [{ "message": { "content": "Local answer" }, "finish_reason": "stop" }]
        }),
    )])
    .await;
    let base = base.join("v1").unwrap();
    let answer = generation::ask_local(&base, "fixture-model", "Hi", |_| {})
        .await
        .unwrap();
    assert_eq!(answer.text, "Local answer");
    assert_eq!(answer.model, "fixture-model");
    let requests = requests.await.unwrap();
    assert!(requests[0].0.starts_with("POST /v1/chat/completions"));
    assert!(
        !requests[0]
            .0
            .to_ascii_lowercase()
            .contains("authorization:")
    );
    assert_eq!(requests[0].1["model"], "fixture-model");
}
