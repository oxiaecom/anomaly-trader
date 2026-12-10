use chrono::NaiveDate;
use laravel::console::{Console, command};

use crate::services::news::{self, DateRange};

/// Import public news feeds or verify them without writing records.
#[command("research:import-news")]
async fn import_news(
    #[arg(long)] source: Option<String>,
    #[arg(long)] catalogue: Option<String>,
    #[arg(long)] from: Option<NaiveDate>,
    #[arg(long)] through: Option<NaiveDate>,
    #[arg(long)] verify: bool,
    console: &mut Console,
) -> laravel::Result<()> {
    let range = match (from, through) {
        (Some(from), Some(through)) => Some(DateRange::new(from, through)?),
        (None, None) => None,
        _ => return Err(laravel::Error::msg("Supply both --from and --through")),
    };
    let catalogue = news::catalogue(catalogue.as_deref())?;
    let mut succeeded = 0;
    let mut failed = 0;
    let mut skipped = 0;
    for feed in catalogue
        .iter()
        .filter(|feed| source.as_ref().is_none_or(|key| key == &feed.key))
    {
        if range.is_some() && source.is_none() && feed.wordpress_archive.is_none() {
            console.line(format!("{}: no supported archive configured", feed.key));
            skipped += 1;
            continue;
        }
        match news::run(feed, range, verify).await {
            Ok(report) => {
                succeeded += 1;
                let archive = if feed.wordpress_archive.is_some() {
                    "WordPress API"
                } else {
                    "not configured"
                };
                console.line(format!(
                    "{}: {} entries, {} inserted, observed {:?} through {:?}, timestamps: {} timed / {} date-only / {} undated; archive: {}",
                    feed.key, report.entries, report.inserted, report.earliest, report.latest,
                    report.timed, report.date_only, report.undated, archive,
                ));
            }
            Err(error) => {
                failed += 1;
                console.line(format!("{}: failed: {error}", feed.key));
            }
        }
    }
    console.line(format!("{succeeded} succeeded; {failed} failed; {skipped} skipped"));
    if succeeded == 0 || failed > 0 {
        return Err(laravel::Error::msg(
            "No successful sources or some sources failed; check per-source results",
        ));
    }
    Ok(())
}

/// Collect live news periodically until this process stops.
#[command("research:collect-news", long_running)]
async fn collect_news(
    /// Source key; repeat to select multiple sources. Defaults to all sources.
    #[arg(long)]
    source: Vec<String>,
    /// Override the bundled feed catalogue.
    #[arg(long)]
    catalogue: Option<String>,
    /// Seconds to wait after each completed round.
    #[arg(long, default_value_t = 300)]
    interval: u32,
    console: &mut Console,
) -> laravel::Result<u8> {
    if interval == 0 {
        return Err(laravel::Error::msg("--interval must be positive"));
    }
    let feeds = news::select_sources(news::catalogue(catalogue.as_deref())?, &source)?;
    let shutdown = console.trap_shutdown()?;
    let interval = std::time::Duration::from_secs(interval.into());

    tokio::select! {
        biased;
        _ = shutdown.wait() => {}
        _ = news::collect(&feeds, interval, |feed, inserted, result| {
            match result {
                Ok(()) => console.line(format!("{}: success, {inserted} inserted", feed.key)),
                Err(error) => console.line(format!("{}: failed, {inserted} inserted: {error}", feed.key)),
            };
        }) => {}
    }
    console.info("News collection stopped.");
    Ok(130)
}
