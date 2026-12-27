//! Sarvam streaming protocol shared by direct and plan-funded transcription.
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use reqwest::multipart::{Form, Part};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::time::timeout;
use tokio_tungstenite::{
    connect_async_with_config,
    tungstenite::{Message, client::IntoClientRequest, protocol::WebSocketConfig},
};
use ts_rs::TS;
use url::Url;

use crate::{
    AppError, ErrorCode,
    account::{endpoint, http_client, loopback_url, read_json},
};

pub const SARVAM: &str = "https://api.sarvam.ai";
pub const SAMPLE_RATE: u32 = 16_000;
pub const MAX_SECONDS: usize = 30;

#[derive(Clone, Copy, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum VoiceProvider {
    Plan,
    Sarvam,
    Local,
}

#[derive(Serialize, TS)]
pub struct VoiceStatus {
    pub plan: bool,
    pub sarvam: bool,
    pub local: bool,
}

fn speech_error() -> AppError {
    AppError::new(
        ErrorCode::Unavailable,
        "Speech recognition could not finish. Try recording again.",
    )
}

pub fn language_code(language: &str) -> Result<String, AppError> {
    let known = "en hi bn kn ml mr or pa ta te gu ur ne kok ks sd sa sat mni brx mai doi as";
    if language == "auto" {
        return Ok(language.to_owned());
    }
    if known.split_ascii_whitespace().any(|code| code == language) {
        return Ok(format!("{language}-IN"));
    }
    Err(AppError::new(
        ErrorCode::InvalidInput,
        "Choose a supported speech language.",
    ))
}

pub fn mulaw(sample: i16) -> u8 {
    let sample = i32::from(sample);
    let size = sample.abs().min(32635) + 132;
    let step = size.ilog2() - 7;
    !(((sample < 0) as u32) << 7 | step << 4 | (size as u32 >> (step + 3)) & 15) as u8
}

pub fn speech_credits(samples: usize) -> f64 {
    samples as f64 / f64::from(SAMPLE_RATE) * 0.49 / 60.0 / 0.10
}

fn validate_audio(samples: &[i16]) -> Result<(), AppError> {
    if !(SAMPLE_RATE as usize / 8..=SAMPLE_RATE as usize * MAX_SECONDS).contains(&samples.len()) {
        return Err(AppError::new(
            ErrorCode::InvalidInput,
            "Record between a fraction of a second and 30 seconds.",
        ));
    }
    Ok(())
}

pub fn validate_language(provider: VoiceProvider, language: &str) -> Result<(), AppError> {
    if matches!(provider, VoiceProvider::Local) {
        if language != "auto"
            && (!(2..=3).contains(&language.len())
                || !language.bytes().all(|byte| byte.is_ascii_lowercase()))
        {
            return Err(AppError::new(
                ErrorCode::InvalidInput,
                "Choose a supported speech language.",
            ));
        }
    } else {
        language_code(language)?;
    }
    Ok(())
}

fn wav(samples: &[i16]) -> Vec<u8> {
    let size = (samples.len() * 2) as u32;
    let mut output = Vec::with_capacity(size as usize + 44);
    output.extend(b"RIFF");
    output.extend((size + 36).to_le_bytes());
    output.extend(b"WAVEfmt ");
    output.extend(16u32.to_le_bytes());
    output.extend(1u16.to_le_bytes()); // PCM
    output.extend(1u16.to_le_bytes()); // mono
    output.extend(SAMPLE_RATE.to_le_bytes());
    output.extend((SAMPLE_RATE * 2).to_le_bytes());
    output.extend(2u16.to_le_bytes()); // bytes per frame
    output.extend(16u16.to_le_bytes());
    output.extend(b"data");
    output.extend(size.to_le_bytes());
    output.extend(samples.iter().flat_map(|sample| sample.to_le_bytes()));
    output
}

pub async fn transcribe_local(
    base: &Url,
    language: &str,
    samples: &[i16],
) -> Result<String, AppError> {
    validate_audio(samples)?;
    validate_language(VoiceProvider::Local, language)?;
    let base = loopback_url(base.as_str())?;
    let form = Form::new()
        .text("model", "whisper-1")
        .text("response_format", "json")
        .text("temperature", "0")
        .part(
            "file",
            Part::bytes(wav(samples))
                .file_name("audio.wav")
                .mime_str("audio/wav")
                .map_err(|_| speech_error())?,
        );
    let form = if language == "auto" {
        form
    } else {
        form.text("language", language.to_owned())
    };
    let response = http_client()?
        .post(endpoint(&base, "audio/transcriptions"))
        .timeout(Duration::from_secs(60))
        .multipart(form)
        .send()
        .await
        .map_err(|_| {
            AppError::new(
                ErrorCode::Unavailable,
                "The local Whisper server is not reachable.",
            )
        })?;
    if !response.status().is_success() {
        return Err(AppError::new(
            ErrorCode::Unavailable,
            "The local Whisper server could not transcribe this recording.",
        ));
    }
    let value: Value = read_json(response).await.map_err(|_| speech_error())?;
    let text = value["text"].as_str().ok_or_else(speech_error)?.trim();
    Ok(text.chars().take(4000).collect())
}

fn refusal(code: u16) -> AppError {
    match code {
        4401 => AppError::new(
            ErrorCode::NotConnected,
            "Reconnect this device in Plan to use voice credits.",
        ),
        4402 | 402 => AppError::new(ErrorCode::Credits, "Your speech credits are used up."),
        401 | 403 | 1003 => AppError::new(
            ErrorCode::Unavailable,
            "The speech service did not accept the current credentials.",
        ),
        _ => speech_error(),
    }
}

pub async fn transcribe(
    base: &Url,
    provider: VoiceProvider,
    secret: &str,
    language: &str,
    samples: &[i16],
) -> Result<String, AppError> {
    validate_audio(samples)?;
    if matches!(provider, VoiceProvider::Local) {
        return Err(AppError::new(
            ErrorCode::InvalidInput,
            "Choose the local transcription endpoint.",
        ));
    }
    let paid = matches!(provider, VoiceProvider::Plan);
    let mut url = endpoint(
        base,
        if paid {
            "speech"
        } else {
            "speech-to-text-realtime/ws"
        },
    );
    let scheme = if url.scheme() == "https" { "wss" } else { "ws" };
    url.set_scheme(scheme).map_err(|_| speech_error())?;
    url.query_pairs_mut()
        .append_pair("language_code", &language_code(language)?);
    if !paid {
        url.query_pairs_mut().extend_pairs([
            ("model", "saaras:v4"),
            ("mode", "codemix"),
            ("stream_type", "fast"),
            ("endpointing", "manual"),
            ("encoding", "mulaw"),
            ("sample_rate", "16000"),
        ]);
    }
    let mut request = url
        .as_str()
        .into_client_request()
        .map_err(|_| speech_error())?;
    let (header, value) = if paid {
        ("authorization", format!("Bearer {secret}"))
    } else {
        ("api-subscription-key", secret.to_owned())
    };
    request
        .headers_mut()
        .insert(header, value.parse().map_err(|_| speech_error())?);
    let config = WebSocketConfig::default()
        .max_message_size(Some(64 * 1024))
        .max_frame_size(Some(64 * 1024));
    let (mut socket, _) = timeout(
        Duration::from_secs(8),
        connect_async_with_config(request, Some(config), false),
    )
    .await
    .map_err(|_| speech_error())?
    .map_err(|error| match error {
        tokio_tungstenite::tungstenite::Error::Http(response)
            if paid && response.status().as_u16() == 401 =>
        {
            refusal(4401)
        }
        tokio_tungstenite::tungstenite::Error::Http(response) => {
            refusal(response.status().as_u16())
        }
        _ => speech_error(),
    })?;
    let result = timeout(Duration::from_secs(20), async {
        while let Some(message) = socket.next().await {
            match message.map_err(|_| speech_error())? {
                Message::Text(message) if event(&message)?["event"] == "session.begin" => break,
                Message::Ping(_) => socket.flush().await.map_err(|_| speech_error())?,
                Message::Close(frame) => {
                    return Err(refusal(frame.map_or(0, |frame| frame.code.into())));
                }
                _ => return Err(speech_error()),
            }
        }
        socket
            .send(Message::text(r#"{"event":"speech_start"}"#))
            .await
            .map_err(|_| speech_error())?;
        for chunk in samples.chunks(3200) {
            let frame: Vec<u8> = chunk.iter().copied().map(mulaw).collect();
            socket
                .send(Message::binary(frame))
                .await
                .map_err(|_| speech_error())?;
        }
        socket
            .send(Message::text(r#"{"event":"speech_end"}"#))
            .await
            .map_err(|_| speech_error())?;
        while let Some(message) = socket.next().await {
            match message.map_err(|_| speech_error())? {
                Message::Text(message) => {
                    let event = event(&message)?;
                    if event["event"] == "transcript.final"
                        && event["utterance_idx"].as_u64() == Some(0)
                    {
                        return Ok(event["text"]
                            .as_str()
                            .unwrap_or_default()
                            .trim()
                            .chars()
                            .take(4000)
                            .collect());
                    }
                    if event["event"] == "error" {
                        return Err(speech_error());
                    }
                }
                Message::Ping(_) => socket.flush().await.map_err(|_| speech_error())?,
                Message::Close(frame) => {
                    return Err(refusal(frame.map_or(0, |frame| frame.code.into())));
                }
                _ => {}
            }
        }
        Err(speech_error())
    })
    .await
    .map_err(|_| speech_error())?;
    let _ = timeout(Duration::from_millis(250), socket.close(None)).await;
    result
}

fn event(message: &str) -> Result<Value, AppError> {
    serde_json::from_str(message).map_err(|_| speech_error())
}
