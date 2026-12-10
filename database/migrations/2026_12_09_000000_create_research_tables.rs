use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("data_sources", |table| {
            table.id();
            table.string("name").unique();
        })
        .await?;
    tx.schema()
        .create("instruments", |table| {
            table.id();
            table.foreign_id("data_source_id").constrained();
            table.big_integer("external_id");
            table.string("symbol");
            table.string("company");
            table.unique(["data_source_id", "external_id"]);
        })
        .await?;
    tx.schema()
        .create("candles", |table| {
            table.id();
            table.foreign_id("instrument_id").constrained();
            table.big_integer("window_start_ms");
            for column in ["open", "high", "low", "close", "volume"] {
                table.string(column);
            }
            table.big_integer("trades");
            table.timestamp("retrieved_at");
            table.unique(["instrument_id", "window_start_ms"]);
        })
        .await?;
    tx.schema()
        .create("source_records", |table| {
            table.id();
            table.foreign_id("data_source_id").constrained();
            table.text("reference");
            table.timestamp("published_at").nullable();
            table.timestamp("retrieved_at");
        })
        .await?;
    tx.schema()
        .create("research_events", |table| {
            table.id();
            table.text("description");
            table.timestamp("scheduled_at").nullable();
            table.timestamp("occurred_at").nullable();
        })
        .await?;
    tx.schema()
        .create("research_event_sources", |table| {
            table.id();
            table.foreign_id("research_event_id").constrained();
            table.foreign_id("source_record_id").constrained();
            table.unique(["research_event_id", "source_record_id"]);
        })
        .await
}
