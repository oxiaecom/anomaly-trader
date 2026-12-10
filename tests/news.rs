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
async fn imported_news_records_classify_without_collapsing_sources(_app: Application) -> laravel::Result<()> {
    use app::services::leadership::{Label, classify_record};

    let title = "Aster appointed Ana Vale as CEO";
    let rss = format!(
        r#"<rss version="2.0"><channel>
        <item><guid>one</guid><link>https://example.org/one</link><title>{title}</title></item>
        <item><guid>two</guid><link>https://example.org/two</link><title>{title}</title></item>
        <item><guid>three</guid><link>https://example.org/three</link><title>Aster denied it fired its CEO</title></item>
    </channel></rss>"#
    );
    let _http = client::fake().with("example.org/feed", client::response().body(rss));
    let source = source();

    assert_eq!(news::run(&source, None, false).await?.inserted, 3);
    assert_eq!(news::run(&source, None, false).await?.inserted, 0);

    let records = SourceRecord::query().get().await?;
    let mut appointment_ids = Vec::new();
    let mut denials = 0;
    for record in records {
        let headline = record.title.as_deref().expect("imported title");
        let result = classify_record(&record, None).expect("classification");
        assert_eq!(result.source_record_id, record.id);
        assert_eq!(result.evidence, Some(headline));
        if headline == title {
            assert_eq!(result.label, Label::Appointment);
            assert_eq!(result.person, Some("Ana Vale"));
            appointment_ids.push(result.source_record_id);

            let passage = "Aster denies the report";
            let qualified = classify_record(&record, Some(passage)).expect("classification");
            assert_eq!(qualified.label, Label::Uncertain);
            assert_eq!(qualified.evidence, Some(passage));
        } else {
            assert_eq!(result.label, Label::Uncertain);
            denials += 1;
        }
    }
    assert_eq!(denials, 1);
    assert_eq!(appointment_ids.len(), 2);
    assert_ne!(appointment_ids[0], appointment_ids[1]);
    Ok(())
}
