mod feed;

use chrono::NaiveDate;
use laravel::db::{self, values};
use laravel::http::client;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Deserialize;
use url::Url;

use crate::models::DataSource;
use feed::{Entry, article_url, canonical_url};

#[derive(Deserialize)]
pub struct Source {
    pub key: String,
    pub publisher: String,
    pub feed: Url,
    pub wordpress_archive: Option<Url>,
}

pub fn catalogue(path: Option<&str>) -> laravel::Result<Vec<Source>> {
    let configured;
    let json = if let Some(path) = path {
        configured = std::fs::read_to_string(path).map_err(message)?;
        &configured
    } else {
        include_str!("catalogue.json")
    };
    let sources: Vec<Source> = serde_json::from_str(json).map_err(message)?;
    let mut keys = std::collections::HashSet::new();
    let mut feeds = std::collections::HashSet::new();
    for source in &sources {
        if source.key.trim().is_empty()
            || source.publisher.trim().is_empty()
            || !keys.insert(&source.key)
            || !feeds.insert(&source.feed)
            || std::iter::once(&source.feed)
                .chain(source.wordpress_archive.as_ref())
                .any(|url| url.scheme() != "https" || !url.username().is_empty() || url.password().is_some())
        {
            return Err(laravel::Error::msg(
                "Expected unique source keys and HTTPS feeds, without credentials, and nonempty publishers",
            ));
        }
    }
    Ok(sources)
}

#[derive(Clone, Copy)]
pub struct DateRange {
    from: NaiveDate,
    through: NaiveDate,
}

impl DateRange {
    pub fn new(from: NaiveDate, through: NaiveDate) -> laravel::Result<Self> {
        if from > through || from.pred_opt().is_none() || through.checked_add_days(chrono::Days::new(2)).is_none() {
            return Err(laravel::Error::msg("Expected an increasing inclusive date range"));
        }
        Ok(Self { from, through })
    }
}

#[derive(Default, Debug)]
pub struct Report {
    pub entries: usize,
    pub inserted: u64,
    pub earliest: Option<NaiveDate>,
    pub latest: Option<NaiveDate>,
    pub timed: usize,
    pub date_only: usize,
    pub undated: usize,
}

pub async fn run(source: &Source, range: Option<DateRange>, verify: bool) -> laravel::Result<Report> {
    let mut report = Report::default();
    let Some(range) = range else {
        import_live(source, verify, &mut report).await?;
        return Ok(report);
    };

    let endpoint = source
        .wordpress_archive
        .as_ref()
        .ok_or_else(|| laravel::Error::msg("No supported archive configured"))?;
    // WordPress filters on the publisher's local date; pad the query and filter date_gmt below.
    let query_start = range.from.pred_opt().unwrap();
    let query_end = range.through.checked_add_days(chrono::Days::new(2)).unwrap();
    let mut page = 1u32;
    loop {
        let mut url = endpoint.clone();
        url.query_pairs_mut()
            .append_pair("after", &format!("{query_start}T00:00:00"))
            .append_pair("before", &format!("{query_end}T00:00:00"))
            .append_pair("orderby", "id")
            .append_pair("order", "asc")
            .append_pair("per_page", "100")
            .append_pair("page", &page.to_string())
            .append_pair("_fields", "id,date_gmt,link,title");
        let response = fetch(&url).await?;
        let retrieved = laravel::now().timestamp();
        let posts: Vec<WordPressPost> = response.json()?;
        let pages = response
            .header("x-wp-totalpages")
            .and_then(|value| value.parse::<u32>().ok())
            .ok_or_else(|| laravel::Error::msg("Archive response missing valid pagination metadata"))?;
        let entries = posts
            .into_iter()
            .filter_map(|post| {
                let published = post.date_gmt.map(|value| format!("{value}Z"));
                Entry::new(
                    Some(format!("wordpress:{}", post.id)),
                    article_url(endpoint, &post.link),
                    post.title.rendered,
                    published.as_deref(),
                )
            })
            .filter(|entry| entry.day.is_some_and(|day| (range.from..=range.through).contains(&day)))
            .collect();
        record(source, entries, retrieved, "archive", verify, &mut report).await?;
        if page >= pages {
            return Ok(report);
        }
        page += 1;
    }
}

#[derive(Deserialize)]
struct WordPressPost {
    id: u64,
    date_gmt: Option<String>,
    link: String,
    title: WordPressTitle,
}

#[derive(Deserialize)]
struct WordPressTitle {
    rendered: String,
}

async fn fetch(url: &Url) -> laravel::Result<client::Response> {
    let response = client::get(url.as_str())
        .header(
            "User-Agent",
            "AnomalyTrader/0.1 (+https://github.com/oxiaecom/anomaly-trader)",
        )
        .timeout(12.seconds())
        .await?
        .ensure_successful()?;
    Ok(response)
}

async fn record(
    source: &Source,
    entries: Vec<Entry>,
    retrieved: Timestamp,
    acquisition: &str,
    verify: bool,
    report: &mut Report,
) -> laravel::Result<()> {
    if entries.is_empty() {
        return Ok(());
    }
    let publisher = if verify {
        None
    } else {
        db::table("data_sources")
            .upsert([values! { name: source.publisher.as_str() }], ["name"], ["name"])
            .await?;
        Some(
            DataSource::query()
                .filter(DataSource::name.eq(source.publisher.as_str()))
                .first_or_fail()
                .await?,
        )
    };
    for entry in entries {
        report.entries += 1;
        if let Some(day) = entry.day {
            report.earliest = Some(report.earliest.map_or(day, |old| old.min(day)));
            report.latest = Some(report.latest.map_or(day, |old| old.max(day)));
        }
        match (entry.time, entry.day) {
            (Some(_), _) => report.timed += 1,
            (_, Some(_)) => report.date_only += 1,
            _ => report.undated += 1,
        }
        if let Some(publisher) = &publisher {
            let reference = entry
                .url
                .as_ref()
                .map(Url::as_str)
                .or(entry.id.as_deref())
                .expect("validated entry");
            let canonical = entry.url.clone().map(canonical_url);
            let publication_date = entry.day.map(|day| day.to_string());
            let connection = db::default_connection()?;
            let inserted = connection
                .query(
                    "INSERT INTO source_records
                     (data_source_id, reference, published_at, retrieved_at, feed_key, entry_id,
                      canonical_url, title, publication_date, acquisition)
                     VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?) ON CONFLICT DO NOTHING",
                )
                .bind(publisher.id)
                .bind(reference)
                .bind(entry.time)
                .bind(retrieved)
                .bind(source.key.as_str())
                .bind(entry.id.as_deref())
                .bind(canonical.as_deref())
                .bind(entry.title)
                .bind(publication_date.as_deref())
                .bind(acquisition)
                .statement()
                .await?
                .rows_affected();
            report.inserted += inserted;

            if inserted == 0 && publication_date.is_some() {
                connection
                    .query(
                        "UPDATE source_records
                         SET published_at = ?, publication_date = ?
                         WHERE id = (
                             SELECT id FROM source_records
                             WHERE feed_key = ? AND (entry_id = ? OR canonical_url = ?)
                             ORDER BY entry_id IS ? DESC LIMIT 1
                         )
                         AND published_at IS NULL AND (publication_date IS NULL OR ? IS NOT NULL)",
                    )
                    .bind(entry.time)
                    .bind(publication_date.as_deref())
                    .bind(source.key.as_str())
                    .bind(entry.id.as_deref())
                    .bind(canonical.as_deref())
                    .bind(entry.id.as_deref())
                    .bind(entry.time)
                    .statement()
                    .await?;
            }
        }
    }
    Ok(())
}

fn message(error: impl std::fmt::Display) -> laravel::Error {
    laravel::Error::msg(error.to_string())
}

pub fn select_sources(sources: Vec<Source>, keys: &[String]) -> laravel::Result<Vec<Source>> {
    for key in keys {
        if !sources.iter().any(|source| &source.key == key) {
            return Err(laravel::Error::msg(format!("Unknown news source: {key}")));
        }
    }
    if sources.is_empty() {
        return Err(laravel::Error::msg("The news catalogue is empty"));
    }

    Ok(sources
        .into_iter()
        .filter(|source| keys.is_empty() || keys.contains(&source.key))
        .collect())
}

pub async fn collect(
    sources: &[Source],
    interval: std::time::Duration,
    mut report_result: impl FnMut(&Source, u64, laravel::Result<()>),
) {
    loop {
        for source in sources {
            let mut report = Report::default();
            let result = import_live(source, false, &mut report).await;
            report_result(source, report.inserted, result);
        }
        tokio::time::sleep(interval).await;
    }
}

async fn import_live(source: &Source, verify: bool, report: &mut Report) -> laravel::Result<()> {
    let response = fetch(&source.feed).await?;
    let retrieved = laravel::now().timestamp();
    let base = Url::parse(response.url()).unwrap_or_else(|_| source.feed.clone());
    let entries = feed::parse(&response.text(), &base)?;
    if entries.is_empty() {
        return Err(laravel::Error::msg("Feed returned no usable entries"));
    }
    record(source, entries, retrieved, "live", verify, report).await
}
