-- Synthetic five-minute candle for the desktop demo; not market data.
BEGIN;
INSERT INTO data_sources (name) VALUES ('Polymarket Perps');
INSERT INTO instruments (data_source_id, external_id, symbol, company)
SELECT id, 19, 'NVDA-USD', 'Nvidia' FROM data_sources WHERE name = 'Polymarket Perps';
INSERT INTO candles (instrument_id, window_start_ms, open, high, low, close, volume, trades, retrieved_at)
SELECT id, unixepoch('2026-12-09T14:00:00Z') * 1000, '125.10', '126.25', '124.50', '125.75', '42', 8, '2026-12-09T15:00:00Z'
FROM instruments WHERE external_id = 19;
COMMIT;
