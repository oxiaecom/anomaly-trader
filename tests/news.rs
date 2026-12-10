use app::models::SourceRecord;
use app::services::news::{self, DateRange, Source};
use laravel::http::client;
use laravel::testing::prelude::*;

fn source() -> Source {
    Source {
        key: "fixture".to_owned(),
        publisher: "Example News".to_owned(),
        feed: "https://example.org/feed".parse().unwrap(),
        wordpress_archive: Some("https://example.org/archive".parse().unwrap()),
    }
}

#[laravel::test]
async fn live_feed_retry_preserves_initial_retrieval_and_publication_precision(
    app: Application,
) -> laravel::Result<()> {
    let rss = r#"<rss version="2.0"><channel>
        <item><guid>one</guid><link>https://example.org/one</link><title>One</title>
            <pubDate>Tue, 02 Jan 2024 23:30:00 -0500</pubDate></item>
        <item><guid>two</guid><title>Two</title><pubDate>2024-01-02</pubDate></item>
        <item><guid>three</guid><title>Three</title></item>
    </channel></rss>"#;
    let _http = client::fake().with(
        "example.org/feed",
        client::sequence()
            .push(503)
            .push(client::response().body(rss))
            .push(client::response().body(rss)),
    );
    let source = source();
    assert!(news::run(&source, None, false).await.is_err());
    assert!(SourceRecord::query().get().await?.is_empty());

    let initial = laravel::now().timestamp();
    let _clock = app.freeze_time();
    let report = news::run(&source, None, false).await?;
    assert_eq!(
        (report.inserted, report.timed, report.date_only, report.undated),
        (3, 1, 1, 1)
    );
    let first = SourceRecord::query()
        .filter(SourceRecord::reference.eq("https://example.org/one"))
        .first_or_fail()
        .await?;
    assert_eq!(first.acquisition.as_deref(), Some("live"));
    assert_eq!(first.published_at, Some("2024-01-03T04:30:00Z".parse()?));
    assert!(first.retrieved_at >= initial);
    let second = SourceRecord::query()
        .filter(SourceRecord::reference.eq("two"))
        .first_or_fail()
        .await?;
    assert_eq!(second.publication_date.as_deref(), Some("2024-01-02"));
    assert_eq!(second.published_at, None);
    let third = SourceRecord::query()
        .filter(SourceRecord::reference.eq("three"))
        .first_or_fail()
        .await?;
    assert_eq!(third.publication_date, None);

    let _later = app.travel(1.hours());
    assert_eq!(news::run(&source, None, false).await?.inserted, 0);
    assert_eq!(
        SourceRecord::query()
            .filter(SourceRecord::id.eq(first.id))
            .first_or_fail()
            .await?
            .retrieved_at,
        first.retrieved_at
    );
    Ok(())
}

#[laravel::test]
async fn archive_pages_filter_utc_dates_and_deduplicate_against_atom(_app: Application) -> laravel::Result<()> {
    let archive_one = json!([
        {"id":1,"link":"https://example.org/one","title":{"rendered":"First"},"date_gmt":"2024-01-02T10:00:00"},
        {"id":2,"link":"https://example.org/outside","title":{"rendered":"Outside"},"date_gmt":"2024-01-03T00:00:00"}
    ]);
    let archive_two = json!([
        {"id":3,"link":"https://example.org/three","title":{"rendered":"Third"},"date_gmt":"2024-01-02T23:59:59"}
    ]);
    let atom = r#"<feed xmlns="http://www.w3.org/2005/Atom" xml:base="https://example.org/">
        <entry><id>urn:example:one</id><title>First</title><link href="one#fragment"/>
            <updated>2024-02-01T00:00:00Z</updated></entry>
        <entry><id>urn:example:four</id><title>Fourth</title><link href="four"/>
            <updated>2024-02-01T00:00:00Z</updated></entry>
    </feed>"#;
    let _http = client::fake()
        .with(
            "example.org/archive*",
            client::sequence()
                .push(client::response().json(archive_one).header("x-wp-totalpages", "2"))
                .push(client::response().json(archive_two).header("x-wp-totalpages", "2")),
        )
        .with("example.org/feed", client::response().body(atom));
    let source = source();
    let day = "2024-01-02".parse().unwrap();
    let range = DateRange::new(day, day)?;
    let backfill = news::run(&source, Some(range), false).await?;
    assert_eq!(
        (backfill.inserted, backfill.earliest, backfill.latest),
        (2, Some(day), Some(day))
    );
    let archived = SourceRecord::query()
        .filter(SourceRecord::reference.eq("https://example.org/one"))
        .first_or_fail()
        .await?;
    assert_eq!(archived.acquisition.as_deref(), Some("archive"));
    assert_eq!(archived.published_at, Some("2024-01-02T10:00:00Z".parse()?));
    assert!(archived.retrieved_at > archived.published_at.unwrap());
    assert_eq!(news::run(&source, None, false).await?.inserted, 1);
    let records = SourceRecord::query().get().await?;
    assert_eq!(records.len(), 3);
    let fresh = records
        .iter()
        .find(|record| record.reference == "https://example.org/four")
        .unwrap();
    assert_eq!(fresh.published_at, None);
    assert_eq!(fresh.acquisition.as_deref(), Some("live"));
    Ok(())
}

#[laravel::test]
async fn backfill_enriches_live_records_and_keeps_meaningful_query_parameters(app: Application) -> laravel::Result<()> {
    let rss = r#"<rss version="2.0"><channel>
        <item><guid>live-one</guid><title>First</title>
            <link>https://example.org/story?id=1&amp;UTM_source=feed&amp;fbclid=click</link>
            <pubDate>2024-01-02</pubDate></item>
        <item><guid>live-two</guid><title>Second</title>
            <link>https://example.org/story?id=2&amp;utm_medium=rss</link>
            <pubDate>Tue, 02 Jan 2024 14:00:00 +0000</pubDate></item>
        <item><guid>live-three</guid><title>Third</title>
            <link>https://example.org/story?id=3</link></item>
    </channel></rss>"#;
    let archive = json!([
        {"id":1,"link":"https://example.org/story?id=1","title":{"rendered":"First"},"date_gmt":"2024-01-02T10:00:00"},
        {"id":2,"link":"https://example.org/story?id=2","title":{"rendered":"Second"},"date_gmt":"2024-01-02T15:00:00"},
        {"id":3,"link":"https://example.org/story?id=3","title":{"rendered":"Third"},"date_gmt":"2024-01-02T16:00:00"}
    ]);
    let _http = client::fake()
        .with("example.org/feed", client::response().body(rss))
        .with(
            "example.org/archive*",
            client::response().json(archive).header("x-wp-totalpages", "1"),
        );
    let source = source();
    news::run(&source, None, false).await?;
    let first = SourceRecord::query()
        .filter(SourceRecord::entry_id.eq("live-one"))
        .first_or_fail()
        .await?;
    assert_eq!(first.published_at, None);
    let second = SourceRecord::query()
        .filter(SourceRecord::entry_id.eq("live-two"))
        .first_or_fail()
        .await?;
    let third = SourceRecord::query()
        .filter(SourceRecord::entry_id.eq("live-three"))
        .first_or_fail()
        .await?;

    app.travel(1.hours());
    let day = "2024-01-02".parse().unwrap();
    let range = DateRange::new(day, day)?;
    let report = news::run(&source, Some(range), false).await?;
    let enriched = SourceRecord::query()
        .filter(SourceRecord::id.eq(third.id))
        .first_or_fail()
        .await?;
    assert_eq!(enriched.published_at, Some("2024-01-02T16:00:00Z".parse()?));
    assert_eq!(report.inserted, 0);
    assert_eq!(SourceRecord::query().get().await?.len(), 3);
    let updated = SourceRecord::query()
        .filter(SourceRecord::id.eq(first.id))
        .first_or_fail()
        .await?;
    assert_eq!(updated.published_at, Some("2024-01-02T10:00:00Z".parse()?));
    assert_eq!(updated.retrieved_at, first.retrieved_at);
    assert_eq!(updated.acquisition.as_deref(), Some("live"));
    assert_eq!(updated.canonical_url.as_deref(), Some("https://example.org/story?id=1"));
    let unchanged = SourceRecord::query()
        .filter(SourceRecord::id.eq(second.id))
        .first_or_fail()
        .await?;
    assert_eq!(unchanged.published_at, second.published_at);
    assert_eq!(unchanged.retrieved_at, second.retrieved_at);
    assert_eq!(news::run(&source, Some(range), false).await?.inserted, 0);
    Ok(())
}

#[laravel::test]
async fn collector_waits_between_rounds_and_retries_failed_sources(app: Application) -> laravel::Result<()> {
    use std::time::Duration;

    let _http = client::fake()
        .with(
            "example.org/feed",
            client::sequence().push(503).push(
                client::response()
                    .body("<rss><channel><item><guid>retry</guid><title>Retry</title></item></channel></rss>"),
            ),
        )
        .with(
            "example.org/other",
            client::response()
                .body("<rss><channel><item><guid>stable</guid><title>Stable</title></item></channel></rss>"),
        );
    let feeds = [
        source(),
        Source {
            key: "other".into(),
            feed: "https://example.org/other".parse()?,
            ..source()
        },
    ];
    let _clock = app.freeze_time();
    let (reports, mut observed) = tokio::sync::mpsc::unbounded_channel();
    let collector = news::collect(&feeds, Duration::from_secs(60), |source, inserted, result| {
        reports.send((source.key.clone(), inserted, result.is_ok())).unwrap();
    });
    tokio::pin!(collector);

    let verify = async {
        assert_eq!(observed.recv().await.unwrap(), ("fixture".into(), 0, false));
        assert_eq!(observed.recv().await.unwrap(), ("other".into(), 1, true));
        let first = SourceRecord::query().first_or_fail().await?;

        // Pause only after the first SQLite round, so its I/O uses real Tokio time.
        tokio::time::pause();
        tokio::time::advance(Duration::from_secs(59)).await;
        assert!(observed.try_recv().is_err());
        let _later = app.travel(1.hours());
        tokio::time::advance(Duration::from_secs(1)).await;
        tokio::time::resume();

        assert_eq!(observed.recv().await.unwrap(), ("fixture".into(), 1, true));
        assert_eq!(observed.recv().await.unwrap(), ("other".into(), 0, true));
        assert_eq!(
            SourceRecord::query()
                .filter(SourceRecord::id.eq(first.id))
                .first_or_fail()
                .await?
                .retrieved_at,
            first.retrieved_at
        );
        Ok(())
    };
    tokio::select! {
        result = verify => result,
        _ = &mut collector => panic!("collector stopped unexpectedly"),
    }
}

#[test]
fn collection_selects_known_source_keys_without_duplicates() {
    let catalogue = news::catalogue(None).unwrap();
    let key = catalogue[0].key.clone();
    let selected = news::select_sources(catalogue, &[key.clone(), key.clone()]).unwrap();
    assert_eq!(selected.len(), 1);
    assert_eq!(selected[0].key, key);
    assert!(news::select_sources(selected, &["unknown".into()]).is_err());
    assert!(news::select_sources(Vec::new(), &[]).is_err());
}
