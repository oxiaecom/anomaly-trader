use laravel::db::{self, values};
use laravel::http::client;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Deserialize;
use serde_json::json;

use crate::models::{Candle, DataSource as Source, Instrument};

pub const CONTRACTS: [(i64, &str, &str); 10] = [
    (19, "NVDA-USD", "Nvidia"),
    (97, "ANT-USD", "Anthropic"),
    (18, "AMZN-USD", "Amazon"),
    (23, "INTC-USD", "Intel"),
    (17, "GOOGL-USD", "Alphabet"),
    (22, "AMD-USD", "AMD"),
    (27, "TSM-USD", "TSMC"),
    (9, "SPCX-USD", "SpaceX"),
    (21, "TSLA-USD", "Tesla"),
    (29, "SNDK-USD", "SanDisk"),
];

const SOURCE: &str = "Polymarket Perps";
const ENDPOINT: &str = "https://api.perpetuals.polymarket.com/v1/info/klines";
const WINDOW_MS: i64 = 300_000;
const DAY_MS: i64 = 86_400_000;

#[derive(Clone, Copy)]
pub struct Period {
    start: i64,
    end: i64,
}

impl Period {
    pub fn new(start: Timestamp, end: Timestamp) -> laravel::Result<Self> {
        let aligned = |time: Timestamp| time.as_nanosecond() % 300_000_000_000 == 0;
        if !aligned(start) || !aligned(end) || start >= end {
            return Err(laravel::Error::msg(
                "Use an increasing range aligned to five-minute UTC boundaries",
            ));
        }
        Ok(Self {
            start: start.as_millisecond(),
            end: end.as_millisecond(),
        })
    }

    pub fn windows(self) -> i64 {
        (self.end - self.start) / WINDOW_MS
    }
}

#[derive(Deserialize)]
struct CandlePage {
    data: Vec<TradeCandle>,
    more: bool,
}

#[derive(Deserialize)]
struct TradeCandle(i64, String, String, String, String, String, i64);

pub async fn import(external_id: i64, period: Period) -> laravel::Result<Vec<Candle>> {
    let (_, symbol, company) = contract(external_id)?;
    if period.end > laravel::now().timestamp().as_millisecond() {
        return Err(laravel::Error::msg("The exclusive end must not be in the future"));
    }
    db::table("data_sources")
        .upsert([values! { name: SOURCE }], ["name"], ["name"])
        .await?;
    let source = Source::query().filter(Source::name.eq(SOURCE)).first_or_fail().await?;
    db::table("instruments")
        .upsert(
            [values! { data_source_id: source.id, external_id: external_id, symbol: symbol, company: company }],
            ["data_source_id", "external_id"],
            ["symbol", "company"],
        )
        .await?;
    let instrument = find_instrument(external_id)
        .await?
        .ok_or_else(|| laravel::Error::msg("Imported instrument not found"))?;

    let mut start = period.start;
    while start < period.end {
        let end = (start + DAY_MS).min(period.end);
        import_day(&instrument, start, end).await.map_err(|error| {
            laravel::Error::msg(format!(
                "{symbol} ({external_id}), UTC milliseconds [{start}, {end}): {error}"
            ))
        })?;
        start = end;
    }
    read(external_id, period).await
}

pub async fn read(external_id: i64, period: Period) -> laravel::Result<Vec<Candle>> {
    contract(external_id)?;
    let Some(instrument) = find_instrument(external_id).await? else {
        return Ok(Vec::new());
    };
    Candle::query()
        .filter(
            Candle::instrument_id.eq(instrument.id)
                & Candle::window_start_ms.ge(period.start)
                & Candle::window_start_ms.lt(period.end),
        )
        .order_by(Candle::window_start_ms.asc())
        .get()
        .await
}

fn contract(external_id: i64) -> laravel::Result<(i64, &'static str, &'static str)> {
    CONTRACTS
        .iter()
        .copied()
        .find(|(id, _, _)| *id == external_id)
        .ok_or_else(|| laravel::Error::msg(format!("Unknown Polymarket contract ID: {external_id}")))
}

async fn find_instrument(external_id: i64) -> laravel::Result<Option<Instrument>> {
    let Some(source) = Source::query().filter(Source::name.eq(SOURCE)).first().await? else {
        return Ok(None);
    };
    Instrument::query()
        .filter(Instrument::data_source_id.eq(source.id) & Instrument::external_id.eq(external_id))
        .first()
        .await
}

async fn import_day(instrument: &Instrument, start: i64, end: i64) -> laravel::Result<()> {
    let response = client::get(ENDPOINT)
        .timeout(30.seconds())
        .query(json!({
            "instrument_id": instrument.external_id,
            "interval": "5m",
            "start_timestamp": start,
            "end_timestamp": end - 1,
        }))
        .await?;
    if !response.successful() {
        return Err(laravel::Error::msg(format!(
            "Polymarket returned HTTP {}",
            response.status()
        )));
    }
    let page: CandlePage = response.json()?;
    // A UTC day fits within the provider's 1,000-candle limit.
    if page.more {
        return Err(laravel::Error::msg("Unexpected continuation for a single day"));
    }

    let retrieved_at = laravel::now().timestamp();
    let mut rows = Vec::new();
    let mut windows = std::collections::HashSet::new();
    for TradeCandle(window, open, high, low, close, volume, trades) in page.data {
        if !(start..end).contains(&window) || window % WINDOW_MS != 0 || trades < 0 || !windows.insert(window) {
            return Err(laravel::Error::msg(format!(
                "Invalid candle window or trade count at {window}"
            )));
        }
        if trades == 0 {
            continue;
        }
        rows.push(values! {
            instrument_id: instrument.id, window_start_ms: window,
            open: open, high: high, low: low, close: close, volume: volume,
            trades: trades, retrieved_at: retrieved_at,
        });
    }
    if !rows.is_empty() {
        db::table("candles")
            .upsert(
                rows,
                ["instrument_id", "window_start_ms"],
                ["open", "high", "low", "close", "volume", "trades"],
            )
            .await?;
    }
    Ok(())
}
