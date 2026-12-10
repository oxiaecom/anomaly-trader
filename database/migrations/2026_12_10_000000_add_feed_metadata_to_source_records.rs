use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("source_records", |table| {
            for column in ["feed_key", "entry_id", "canonical_url", "title", "publication_date", "acquisition"] {
                table.text(column).nullable();
            }
            table.unique(["feed_key", "entry_id"]);
            table.unique(["feed_key", "canonical_url"]);
        })
        .await
}
