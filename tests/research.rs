use app::models::{DataSource, ResearchEvent, ResearchEventSource, SourceRecord};
use app::services::polymarket::{self, Period};
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

#[laravel::test]
async fn candle_import_retries_and_preserves_gaps_and_order(_app: Application) -> laravel::Result<()> {
    let period = Period::new("2026-01-01T00:00:00Z".parse()?, "2026-01-01T00:20:00Z".parse()?)?;
    let start = 1_767_225_600_000_i64;
    let candles = json!({
        "more": false,
        "data": [
            [start + 900_000, "2.00", "2.10", "1.90", "2.05", "0.00100", 2],
            [start + 300_000, "2.00", "2.00", "2.00", "2.00", "0", 0],
            [start, "1.00", "2.00", "1.00", "2.00", "7.2", 3]
        ]
    });
    let _http = client::fake().with(
        "api.perpetuals.polymarket.com/*",
        client::sequence().push(503).push(candles.clone()).push(candles),
    );

    let error = polymarket::import(19, period).await.unwrap_err();
    assert!(error.to_string().contains("503"));
    assert!(polymarket::read(19, period).await?.is_empty());

    polymarket::import(19, period).await?;
    polymarket::import(19, period).await?;
    let stored = polymarket::read(19, period).await?;
    assert_eq!(
        stored.iter().map(|candle| candle.window_start_ms).collect::<Vec<_>>(),
        [start, start + 900_000]
    );
    assert_eq!(stored[1].volume, "0.00100");
    assert_eq!(stored[1].trades, 2);
    assert_eq!(period.windows(), 4);
    assert!(polymarket::read(18, period).await?.is_empty());
    Ok(())
}

#[laravel::test]
async fn independent_sources_can_later_support_an_event_without_an_instrument(
    _app: Application,
) -> laravel::Result<()> {
    let source = create!(DataSource {
        name: "Example publisher".to_owned()
    })
    .await?;
    let published_at: laravel::time::Timestamp = "2026-01-28T19:01:00Z".parse()?;
    let retrieved_at: laravel::time::Timestamp = "2026-01-29T00:00:00Z".parse()?;
    let first = create!(SourceRecord {
        data_source_id: source.id,
        reference: "https://example.org/decision".to_owned(),
        published_at: Some(published_at),
        retrieved_at: retrieved_at,
    })
    .await?;
    let second = create!(SourceRecord {
        data_source_id: source.id,
        reference: "meeting transcript".to_owned(),
        published_at: None,
        retrieved_at: retrieved_at,
    })
    .await?;
    let occurred_at: laravel::time::Timestamp = "2026-01-28T19:00:00Z".parse()?;
    let event = create!(ResearchEvent {
        description: "Fed decision".to_owned(),
        scheduled_at: None,
        occurred_at: Some(occurred_at),
    })
    .await?;
    for record in [first, second] {
        create!(ResearchEventSource {
            research_event_id: event.id,
            source_record_id: record.id
        })
        .await?;
        let stored = SourceRecord::find_or_fail(record.id).await?;
        assert_eq!(stored.published_at, record.published_at);
        assert_eq!(stored.retrieved_at, retrieved_at);
    }
    let links = ResearchEventSource::query()
        .filter(ResearchEventSource::research_event_id.eq(event.id))
        .get()
        .await?;
    assert_eq!(links.len(), 2);
    assert_eq!(
        ResearchEvent::find_or_fail(event.id).await?.occurred_at,
        Some(occurred_at)
    );
    Ok(())
}

#[laravel::test]
async fn candle_reimport_preserves_first_retrieval(app: Application) -> laravel::Result<()> {
    let period = Period::new("2026-01-01T00:00:00Z".parse()?, "2026-01-01T00:05:00Z".parse()?)?;
    let window = 1_767_225_600_000_i64;
    let _http = client::fake().with(
        "api.perpetuals.polymarket.com/*",
        client::sequence()
            .push(json!({ "more": false, "data": [[window, "1", "2", "1", "1", "7", 3]] }))
            .push(json!({ "more": false, "data": [[window, "1", "2", "1", "2", "8", 4]] })),
    );
    let first_retrieval: Timestamp = "2026-01-02T00:00:00Z".parse()?;
    let second_retrieval: Timestamp = "2026-01-03T00:00:00Z".parse()?;
    {
        let _time = app.travel_to(first_retrieval);
        let first = polymarket::import(19, period).await?;
        assert_eq!(first[0].retrieved_at, first_retrieval);
    }
    let _time = app.travel_to(second_retrieval);
    let stored = polymarket::import(19, period).await?;
    app.assert_database_count("candles", 1).await;
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].window_start_ms, window);
    assert_eq!(stored[0].close, "2");
    assert_eq!(stored[0].retrieved_at, first_retrieval);
    Ok(())
}

#[laravel::test]
async fn research_commands_reject_blank_fields_without_writing(app: Application) {
    app.command_args(["research:add-event", " 	 "])
        .await
        .assert_failed()
        .assert_error_output_contains("Event description must not be blank");
    app.assert_database_count("research_events", 0).await;

    for (publisher, reference, error) in [
        (" 	 ", "https://example.org/decision", "Publisher must not be blank"),
        ("Example publisher", " 	 ", "Source reference must not be blank"),
    ] {
        app.command_args(["research:add-source", publisher, reference])
            .await
            .assert_failed()
            .assert_error_output_contains(error);
        app.assert_database_count("data_sources", 0).await;
        app.assert_database_count("source_records", 0).await;
    }
}

#[laravel::test]
async fn read_candles_distinguishes_unknown_contract_from_empty_history(app: Application) {
    let start = "2026-01-01T00:00:00Z";
    let end = "2026-01-01T00:05:00Z";
    app.command_args(["research:read-candles", "999999", start, end])
        .await
        .assert_failed()
        .assert_error_output_contains("Unknown Polymarket contract ID: 999999");
    app.command_args(["research:read-candles", "19", start, end])
        .await
        .assert_exit_code(0)
        .assert_no_output();
}
