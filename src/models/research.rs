use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct DataSource {
    pub id: u64,
    pub name: String,
}

#[model]
pub struct Instrument {
    pub id: u64,
    pub data_source_id: u64,
    pub external_id: i64,
    pub symbol: String,
    pub company: String,
}

#[model]
pub struct Candle {
    pub id: u64,
    pub instrument_id: u64,
    pub window_start_ms: i64,
    pub open: String,
    pub high: String,
    pub low: String,
    pub close: String,
    pub volume: String,
    pub trades: i64,
    pub retrieved_at: Timestamp,
}

#[model]
pub struct SourceRecord {
    pub id: u64,
    pub data_source_id: u64,
    pub reference: String,
    pub published_at: Option<Timestamp>,
    pub retrieved_at: Timestamp,
    pub feed_key: Option<String>,
    pub entry_id: Option<String>,
    pub canonical_url: Option<String>,
    pub title: Option<String>,
    pub publication_date: Option<String>,
    pub acquisition: Option<String>,
}

#[model]
pub struct ResearchEvent {
    pub id: u64,
    pub description: String,
    pub scheduled_at: Option<Timestamp>,
    pub occurred_at: Option<Timestamp>,
}

#[model(table = "research_event_sources")]
pub struct ResearchEventSource {
    pub id: u64,
    pub research_event_id: u64,
    pub source_record_id: u64,
}
