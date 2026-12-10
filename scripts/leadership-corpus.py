"""Load a reviewed English-language archive slice into a migrated research SQLite DB."""

import argparse
from collections import Counter
import csv
from datetime import date, datetime, timedelta, timezone
import json
from pathlib import Path
import sqlite3
from urllib.parse import parse_qsl, urlencode, urlsplit, urlunsplit

LABELS = ("dismissal", "voluntary_departure", "appointment", "reappointment",
          "unrelated", "uncertain")


def rows(path):
    with path.open(encoding="utf-8", newline="") as file:
        return list(csv.DictReader(file, delimiter="\t"))


def canonical(url):
    parts = urlsplit(url)
    if parts.scheme != "https" or not parts.hostname or parts.username or parts.password:
        raise ValueError("Expected a public HTTPS source URL")
    query = sorted((key, value) for key, value in parse_qsl(parts.query, keep_blank_values=True)
                   if not key.lower().startswith("utm_") and key.lower() not in {"fbclid", "gclid"})
    return urlunsplit(("https", parts.netloc.lower(), parts.path.rstrip("/") or "/",
                       urlencode(query), ""))


def timestamp(value):
    time = datetime.fromisoformat(value.replace("Z", "+00:00"))
    if time.utcoffset() is None:
        raise ValueError("Timestamp must include its UTC offset")
    return time


def validate(corpus, benchmark):
    if not corpus or not benchmark or any(not row["group"] or not row["url"] for row in benchmark):
        raise ValueError("Supply a nonempty corpus and the complete held-out group/URL manifest")
    held_groups = {row["group"] for row in benchmark}
    held_urls = {canonical(row["url"]) for row in benchmark}
    groups, urls = {}, {}
    for row in corpus:
        group, label, split = row["group"], row["label"], row["split"]
        signature = (label, split, row["instrument"])
        url = canonical(row["url"])
        if not group or label not in LABELS or split not in {"train", "evaluation"}:
            raise ValueError("Invalid group, label or split")
        if group in held_groups or url in held_urls:
            raise ValueError(f"Existing benchmark overlap: {group}")
        if groups.setdefault(group, signature) != signature:
            raise ValueError(f"Conflicting label, split or instrument: {group}")
        if url in urls:
            raise ValueError(f"Repeated canonical source URL: {url}")
        urls[url] = group
        day = date.fromisoformat(row["publication_date"])
        precision = row["precision"]
        if precision not in {"day", "minute", "second"}:
            raise ValueError(f"Invalid publication precision: {group}")
        published = row["published_at"]
        if (precision == "day") != (not published):
            raise ValueError(f"Publication time and precision disagree: {group}")
        retrieved = timestamp(row["retrieved_at"])
        if published:
            instant = timestamp(published)
            if (instant.date() != day or instant > retrieved or instant.microsecond
                    or (precision == "minute" and instant.second)):
                raise ValueError(f"Invalid publication instant: {group}")
        elif day > retrieved.date():
            raise ValueError(f"Publication date precedes no retrieval: {group}")
        if not all(row[field].strip() for field in ("publisher", "title", "evidence")):
            raise ValueError(f"Missing source metadata or evidence locator: {group}")
        if row["instrument"]:
            int(row["instrument"])
    return groups


def sqlite_timestamp(value):
    return timestamp(value).astimezone(timezone.utc).isoformat() if value else None


def replay(connection, reports):
    if reports[0]["label"] in {"unrelated", "uncertain"}:
        return "not_confirmed"
    first_day = min(row["publication_date"] for row in reports)
    earliest = [row for row in reports if row["publication_date"] == first_day]
    if any(not row["published_at"] for row in earliest):
        return "date_only"
    report = min(earliest, key=lambda row: timestamp(row["published_at"]))
    if not report["instrument"]:
        return "no_mapped_contract"
    start = timestamp(report["published_at"])
    # For a minute-precision timestamp, use the end of the possible minute.
    if report["precision"] == "minute":
        start += timedelta(seconds=59)
    window = 300_000
    start_ms = int(start.timestamp()) * 1000
    start_ms = ((start_ms + window - 1) // window) * window
    before = int(timestamp(report["published_at"]).timestamp()) * 1000
    before = (before // window) * window - window
    expected = [before, *range(start_ms, start_ms + 6 * window, window)]
    actual = connection.execute(
        """SELECT c.window_start_ms FROM candles c
           JOIN instruments i ON i.id = c.instrument_id
           JOIN data_sources d ON d.id = i.data_source_id
           WHERE d.name = 'Polymarket Perps' AND i.external_id = ?
           AND c.window_start_ms BETWEEN ? AND ? ORDER BY c.window_start_ms""",
        (int(report["instrument"]), expected[0], expected[-1]),
    )
    return "eligible" if set(expected) <= {row[0] for row in actual} else "candle_gap"


def load(connection, corpus, benchmark):
    groups = validate(corpus, benchmark)
    reports = {}
    event_ids, source_ids = {}, {}
    with connection:
        # Serialize replay/retry without changing the shared research schema.
        connection.execute("BEGIN IMMEDIATE")
        for row in corpus:
            group = row["group"]
            reports.setdefault(group, []).append(row)
            description = f"leadership-corpus:{group}"
            if group not in event_ids:
                existing = connection.execute(
                    "SELECT id FROM research_events WHERE description = ?", (description,)
                ).fetchone()
                event_ids[group] = existing[0] if existing else connection.execute(
                    "INSERT INTO research_events (description) VALUES (?)", (description,)
                ).lastrowid

            connection.execute("INSERT OR IGNORE INTO data_sources (name) VALUES (?)",
                               (row["publisher"],))
            source = connection.execute(
                """INSERT INTO source_records
                   (data_source_id, reference, published_at, retrieved_at, feed_key,
                    entry_id, canonical_url, title, publication_date, acquisition)
                   VALUES ((SELECT id FROM data_sources WHERE name = ?), ?, ?, ?,
                           'leadership-corpus', ?, ?, ?, ?, 'archive')
                   ON CONFLICT(feed_key, canonical_url) DO NOTHING RETURNING id""",
                (row["publisher"], row["url"], sqlite_timestamp(row["published_at"]),
                 sqlite_timestamp(row["retrieved_at"]), canonical(row["url"]), canonical(row["url"]),
                 row["title"], row["publication_date"]),
            ).fetchone()
            if source is None:
                source = connection.execute(
                    """SELECT id FROM source_records WHERE feed_key = 'leadership-corpus'
                       AND canonical_url = ?""", (canonical(row["url"]),)
                ).fetchone()
            source_ids[row["url"]] = source[0]
            event_id = event_ids[group]
            linked = connection.execute(
                "SELECT research_event_id FROM research_event_sources WHERE source_record_id = ?",
                source,
            ).fetchall()
            if any(existing != event_id for (existing,) in linked):
                raise ValueError(f"Source already belongs to another event: {row['url']}")
            connection.execute(
                """INSERT OR IGNORE INTO research_event_sources
                   (research_event_id, source_record_id) VALUES (?, ?)""", (event_id, source[0])
            )

        return {
            "archive_only": True,
            "source_record_ids": source_ids,
            "sources": dict(Counter(row["publisher"] for row in corpus)),
            "precision": dict(Counter(row["precision"] for row in corpus)),
            "publication_range": [min(row["publication_date"] for row in corpus),
                                  max(row["publication_date"] for row in corpus)],
            "event_counts": {
                split: {label: sum(meta[:2] == (label, split) for meta in groups.values())
                        for label in LABELS}
                for split in ("train", "evaluation")
            },
            "events": {group: {"event_id": event_ids[group], "label": groups[group][0],
                               "split": groups[group][1], "replay": replay(connection, records)}
                       for group, records in reports.items()},
        }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("database", type=Path)
    parser.add_argument("corpus", type=Path)
    parser.add_argument("benchmark", type=Path)
    args = parser.parse_args()
    try:
        with sqlite3.connect(args.database.resolve().as_uri() + "?mode=rw", uri=True) as connection:
            connection.execute("PRAGMA foreign_keys = ON")
            print(json.dumps(load(connection, rows(args.corpus), rows(args.benchmark)), indent=2))
    except (KeyError, ValueError, OSError, sqlite3.Error) as error:
        parser.exit(1, f"{error}\n")


if __name__ == "__main__":
    main()
