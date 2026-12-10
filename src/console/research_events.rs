use laravel::console::{Console, command};
use laravel::db::{self, values};
use laravel::model::create;
use laravel::time::Timestamp;

use crate::models::{DataSource, ResearchEvent, ResearchEventSource, SourceRecord};

/// Save a source reference independently of any event.
#[command("research:add-source")]
async fn add_source(
    publisher: String,
    reference: String,
    #[arg(long)] published_at: Option<Timestamp>,
    console: &mut Console,
) -> laravel::Result<()> {
    if publisher.trim().is_empty() {
        return Err(laravel::Error::msg("Publisher must not be blank"));
    }
    if reference.trim().is_empty() {
        return Err(laravel::Error::msg("Source reference must not be blank"));
    }
    db::table("data_sources")
        .upsert([values! { name: publisher.as_str() }], ["name"], ["name"])
        .await?;
    let source = DataSource::query()
        .filter(DataSource::name.eq(publisher.as_str()))
        .first_or_fail()
        .await?;
    let record = create!(SourceRecord {
        data_source_id: source.id,
        reference: reference,
        published_at: published_at,
        retrieved_at: laravel::now().timestamp(),
    })
    .await?;
    console.line(record.id.to_string());
    Ok(())
}

/// Record an event without assigning it to an instrument.
#[command("research:add-event")]
async fn add_event(
    description: String,
    #[arg(long)] scheduled_at: Option<Timestamp>,
    #[arg(long)] occurred_at: Option<Timestamp>,
    console: &mut Console,
) -> laravel::Result<()> {
    if description.trim().is_empty() {
        return Err(laravel::Error::msg("Event description must not be blank"));
    }
    let event = create!(ResearchEvent {
        description: description,
        scheduled_at: scheduled_at,
        occurred_at: occurred_at,
    })
    .await?;
    console.line(event.id.to_string());
    Ok(())
}

/// Link an existing source record to an existing event.
#[command("research:link-source")]
async fn link_source(event_id: u64, source_record_id: u64) -> laravel::Result<()> {
    create!(ResearchEventSource {
        research_event_id: event_id,
        source_record_id: source_record_id,
    })
    .await?;
    Ok(())
}
