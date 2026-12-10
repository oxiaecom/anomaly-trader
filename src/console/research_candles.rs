use laravel::console::{Console, command};
use laravel::time::Timestamp;

use crate::services::polymarket::{self, CONTRACTS, Period};

/// Import historical five-minute Polymarket trade candles.
#[command("research:import-candles")]
async fn import_candles(
    /// Inclusive UTC start (RFC 3339).
    start: Timestamp,
    /// Exclusive UTC end (RFC 3339).
    end: Timestamp,
    /// Import just one external Polymarket contract ID.
    #[arg(long)]
    instrument: Option<i64>,
    console: &mut Console,
) -> laravel::Result<u8> {
    let period = Period::new(start, end)?;
    if instrument.is_some_and(|id| !CONTRACTS.iter().any(|contract| contract.0 == id)) {
        return Err(laravel::Error::msg("Unknown pilot contract"));
    }
    let mut exit_code = 0;
    for (id, symbol, _) in CONTRACTS {
        if instrument.is_some_and(|selected| selected != id) {
            continue;
        }
        match polymarket::import(id, period).await {
            Ok(candles) => console.line(format!(
                "{symbol} ({id}): {} / {} windows stored",
                candles.len(),
                period.windows(),
            )),
            Err(error) => {
                console.error(format!("{symbol} ({id}) [{start}, {end}): {error}"));
                exit_code = 1;
            }
        };
    }
    Ok(exit_code)
}

/// Read stored candles in chronological order as newline-delimited JSON.
#[command("research:read-candles")]
async fn read_candles(
    /// External Polymarket contract ID.
    instrument: i64,
    /// Inclusive UTC start (RFC 3339).
    start: Timestamp,
    /// Exclusive UTC end (RFC 3339).
    end: Timestamp,
    console: &mut Console,
) -> laravel::Result<()> {
    let period = Period::new(start, end)?;
    for candle in polymarket::read(instrument, period).await? {
        console.line(serde_json::to_string(&candle)?);
    }
    Ok(())
}
