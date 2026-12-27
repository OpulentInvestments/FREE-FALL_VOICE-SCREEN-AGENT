//! Aggregate device usage locally. Prompts and transcripts are never stored here.
use std::{
    fs::File,
    io::{self, Read},
    path::{Path, PathBuf},
    time::Duration,
};

use rusqlite::{Connection, TransactionBehavior, params};
use serde::Deserialize;

use crate::{
    AppError, ErrorCode,
    account::{Usage, UsagePeriods},
};

#[derive(Clone)]
pub struct UsageStore(pub PathBuf);

#[derive(Deserialize)]
struct LegacySettings {
    cloud_usage: Option<LegacyUsage>,
}

#[derive(Deserialize)]
struct LegacyUsage {
    daily: Option<LegacyPeriod>,
    monthly: Option<LegacyPeriod>,
}

#[derive(Deserialize)]
struct LegacyPeriod {
    date: String,
    #[serde(default)]
    speech: f64,
    #[serde(default)]
    requests: f64,
    #[serde(default)]
    credits: f64,
}

fn failure() -> AppError {
    AppError::new(ErrorCode::Storage, "Local usage records are unavailable.")
}

impl UsageStore {
    fn connect(&self) -> Result<Connection, AppError> {
        let connection = Connection::open(&self.0).map_err(|_| failure())?;
        connection
            .busy_timeout(Duration::from_secs(3))
            .map_err(|_| failure())?;
        connection
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS usage_by_day (
                day TEXT PRIMARY KEY,
                speech_seconds REAL NOT NULL,
                ai_requests INTEGER NOT NULL,
                credits REAL NOT NULL
            );
            CREATE TABLE IF NOT EXISTS legacy_usage (
                period TEXT PRIMARY KEY,
                stamp TEXT NOT NULL,
                speech_seconds REAL NOT NULL,
                ai_requests INTEGER NOT NULL,
                credits REAL NOT NULL
            );",
            )
            .map_err(|_| failure())?;
        Ok(connection)
    }

    pub fn import_legacy(&self, path: &Path) -> Result<(), AppError> {
        let mut connection = self.connect()?;
        let imported = connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM legacy_usage WHERE period = 'imported')",
                [],
                |row| row.get::<_, bool>(0),
            )
            .map_err(|_| failure())?;
        if imported {
            return Ok(());
        }
        let file = match File::open(path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(_) => return Err(failure()),
        };
        let mut bytes = Vec::new();
        file.take(4 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| failure())?;
        if bytes.len() > 4 * 1024 * 1024 {
            return Err(failure());
        }
        let data = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&bytes);
        let settings: LegacySettings = serde_json::from_slice(data).map_err(|_| failure())?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| failure())?;
        let marker = transaction
            .execute(
                "INSERT OR IGNORE INTO legacy_usage VALUES ('imported', '', 0, 0, 0)",
                [],
            )
            .map_err(|_| failure())?;
        if marker == 1
            && let Some(usage) = settings.cloud_usage
        {
            for (period, value) in [("daily", usage.daily), ("monthly", usage.monthly)] {
                if let Some(value) = value {
                    transaction
                        .execute(
                            "INSERT INTO legacy_usage VALUES (?1, ?2, ?3, ?4, ?5)",
                            params![
                                period,
                                value.date,
                                value.speech.max(0.0),
                                value.requests.round() as u32,
                                value.credits.max(0.0)
                            ],
                        )
                        .map_err(|_| failure())?;
                }
            }
        }
        transaction.commit().map_err(|_| failure())
    }

    pub fn record(
        &self,
        speech_seconds: f64,
        ai_requests: u32,
        credits: f64,
    ) -> Result<(), AppError> {
        self.connect()?.execute(
            "INSERT INTO usage_by_day VALUES (date('now','localtime'), ?1, ?2, ?3)
             ON CONFLICT(day) DO UPDATE SET speech_seconds = speech_seconds + excluded.speech_seconds,
             ai_requests = ai_requests + excluded.ai_requests, credits = credits + excluded.credits",
            params![speech_seconds, ai_requests, credits],
        ).map_err(|_| failure())?;
        Ok(())
    }

    pub fn periods(&self) -> Result<UsagePeriods, AppError> {
        let connection = self.connect()?;
        let sum = |period: &str, legacy: &str| {
            connection.query_row(
                "SELECT coalesce(sum(speech_seconds), 0), coalesce(sum(ai_requests), 0),
                 coalesce(sum(credits), 0) FROM (
                    SELECT speech_seconds, ai_requests, credits FROM usage_by_day
                    WHERE substr(day, 1, length(strftime(?1,'now','localtime'))) = strftime(?1,'now','localtime')
                    UNION ALL
                    SELECT speech_seconds, ai_requests, credits FROM legacy_usage
                    WHERE period = ?2 AND stamp = strftime(?1,'now','localtime')
                )",
                [period, legacy],
                |row| Ok(Usage { speech_seconds: row.get(0)?, ai_requests: row.get(1)?, credits: row.get(2)? }),
            ).map_err(|_| failure())
        };
        Ok(UsagePeriods {
            today: sum("%Y-%m-%d", "daily")?,
            month: sum("%Y-%m", "monthly")?,
        })
    }
}
