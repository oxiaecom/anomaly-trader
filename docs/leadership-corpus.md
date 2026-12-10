# Historical leadership-news pilot

This English-language pilot is an offline input for #16 and #17, not a
representative sample or a live news feed. The
[source manifest](leadership-corpus-sources.txt) pins the public documents:
EDGAR filings and exhibits, an issuer release on GlobeNewswire, an Apple
Newsroom release, and a public report of a corporate denial. Collect more
examples by reviewing Form 8-K Item 5.02 and the corresponding corporate
announcement. Do not assume a termination-of-employment clause documents
a dismissal, or that the filing date equals the effective date.

## Reload

Use Python 3.10+ with SQLite 3.35+ and a separate migrated research database.
Keep the originals, reviewed TSVs, SQLite file and report outside Git.

1. Open the URLs in the manifest or download them to local storage using
   `curl --fail --location --user-agent "$research_contact" "$url" -o "$file"`.
   Use your own descriptive contact user agent for EDGAR and fetch serially.
   Keep the original URL, retrieval timestamp and, for a byte-identical
   rerun, retain the downloaded file and its SHA-256 hash. If a source returns
   HTTP 403, record the access gap; review the official archive in a browser
   if available. Do not treat an error page as a source.
2. Keep a UTF-8 tab-separated review file with one row per document and the
   following header (each space below represents a tab):
   `group split label publisher publication_date published_at precision instrument url title evidence retrieved_at`.
   Use `train` or `evaluation`. Supported labels are `dismissal`,
   `voluntary_departure`, `appointment`, `reappointment`, `unrelated`, and
   `uncertain`. Use a stable group shared across all reports of one episode
   and a single reviewed focus/label for that episode. Include a passage
   locator and reviewer paraphrase in `evidence`; retain verbatim passages
   privately only where permitted. Correct a revised review by rebuilding
   a fresh corpus database.
3. Use a source-local ISO date and a timezone-aware ISO timestamp when the
   archive exposes one. Set `precision` to `day`, `minute`, or `second`.
   Leave `published_at` empty for date-only records. EDGAR index acceptance
   time (Eastern time, including DST) is used as an archive availability
   proxy for the filed document, not the first corporate announcement or
   observed live receipt. Keep the timestamp basis in the evidence notes.
   `retrieved_at` is the UTC time of actual archive access/review, not an
   inferred event time. Leave `instrument` empty unless a reviewed mapping
   to an existing Perps external contract ID is available.
4. Supply a separate held-out TSV with `group` and `url` columns, containing
   the existing #16 held-out headlines, their archive passage URLs, and the
   older grouped archive holdout. Use matching group IDs and review company,
   person and episode manually before loading: URL normalization removes
   fragments and common tracking parameters but cannot detect syndication,
   mirrors, or independently assigned aliases. Never modify the original
   held-out files.

From a configured checkout, set an isolated database path and run:

```sh
corpus_dir="$(mktemp -d)"
export DATABASE_URL="sqlite://${corpus_dir}/corpus.sqlite?mode=rwc"
cargo run --locked -- migrate
# Optional: populate verified contracts/intervals using research:import-candles.
python3 scripts/leadership-corpus.py "$corpus_dir/corpus.sqlite" \
  /path/to/review.tsv /path/to/held-out-index.tsv > "$corpus_dir/report.json"
```

The loader writes standalone source records plus existing event/source links
in one transaction. Rerunning the same input is idempotent. The original
review file remains the annotation record; the report maps review URLs to
source IDs. No downloaded bodies, labels file, or benchmark are stored in Git.
Separate research news ingestion (`research:import-news`) keeps working
unchanged; the curated source key distinguishes archive reviews from live
feed observations, even at a shared URL.

## Observed pilot coverage

Nine reviewed documents (six EDGAR, one issuer wire release, one corporate
newsroom page, one denial report), January 18, 2022 to April 1, 2026:
six second-precision, one minute-precision and two date-only. Several are
retrospective: their archive timestamp must not be used to date the original
leadership change. The group counts are:

| Label | Train | New evaluation |
| --- | ---: | ---: |
| Dismissal | 1 | 0 |
| Voluntary departure | 0 | 1 |
| Appointment | 1 | 0 |
| Reappointment | 1 | 0 |
| Unrelated | 1 | 1 |
| Uncertain | 0 | 1 |

The AgEagle and Integer documents stay grouped within train. The denial,
historical reference and merger exit distinguish a non-event from an exit
whose reason is unclear. No matched groups or canonical URLs were found in
the existing held-out index. This convenience sample is too small and
label-imbalanced to measure classifier quality; it does not replace #16's
benchmark. Direct EDGAR and GlobeNewswire downloads returned HTTP 403 during
verification; the documents and filing metadata were reviewed through
public web archive access instead. No byte-for-byte EDGAR snapshot is claimed.

For #17, **0 of 7 groups qualify**. Four confirmed groups have precise
archive times but no mapped contract in the existing ten-contract Perps
pilot; three are negative or uncertain rather than confirmed changes.
The local candle sample covers December 9, 2026 14:00–14:55 UTC, unevenly
by contract, later than every reviewed publication. No live receipt
timestamps exist for this corpus.

The join requires the last fully closed five-minute bar before publication
and six consecutive bars beginning at the next boundary (or the boundary
itself when exactly aligned). A bar straddling publication is excluded;
minute-level timestamps are conservatively advanced to the last possible
second for the first outcome bar. Missing bars are reported, not filled.
Eligibility is a coverage test, not a return estimate or proof that the
archive was the first place the news appeared.
