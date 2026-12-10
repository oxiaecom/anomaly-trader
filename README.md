# AnomalyTrader

Open-source trading research platform for exploring market anomalies and testing trading hypotheses.

AnomalyTrader starts with Laravel Rust, Svelte 5, TypeScript and Inertia. The local setup uses SQLite.

## Local setup

Install Rust with rustup and Node.js 24.11 or newer in the Node 24 LTS line. Rustup selects the compiler version from `rust-toolchain.toml`.

```sh
cp .env.example .env
npm ci
cargo run -- key:generate
cargo run -- migrate
npm run dev
```

Open [localhost:8000](http://localhost:8000).

## Historical research pilot

After migrating the database, import public Polymarket Perps trade candles and read them as newline-delimited JSON:

```sh
cargo run -- research:import-candles 2026-12-09T14:00:00Z 2026-12-09T15:00:00Z
cargo run -- research:read-candles 19 2026-12-09T14:00:00Z 2026-12-09T15:00:00Z
```

Use five-minute boundaries with an inclusive start and an exclusive end. Candle starts are stored as Unix milliseconds (UTC); decimal values remain strings. Windows without trades are not filled. Failed requests identify the affected contract and range; use `--instrument <id>` with the import command to retry only that contract. Previously saved windows remain available.

Source records can be created before an event exists. Both creation commands print the new ID. Pass those IDs to the link command; repeat it with a different source record to attach more sources.

```sh
cargo run -- research:add-source "Example publisher" "https://example.org/decision" --published-at 2026-01-28T19:01:00Z
cargo run -- research:add-event "Example rate decision" --occurred-at 2026-01-28T19:00:00Z
cargo run -- research:link-source <event-id> <source-record-id>
```

## Leadership news classification

Call `app::services::leadership::classify(source_record_id, &[headline, summary])`
from Rust with original English text. The serializable result includes the source
ID, classifier version, label, optional verbatim evidence, and optional company,
person and role. Entity extraction currently covers explicit “company appointed
person as role” and equivalent reappointment constructions. No record is
created, altered or merged. For news records from
[#15](https://github.com/oxiaecom/anomaly-trader/issues/15), call
`classify_record(&record, passage)`. The importer stores a title, not article
text. Pass an optional original source passage; when neither input contains
text, the adapter returns `None`.

The labels are `dismissal`, `voluntary_departure`, `appointment`,
`reappointment`, `unrelated` (no recognized event cue), and `uncertain`
(qualified, unsupported or conflicting change cues). Treat these as research
labels, not verified facts. The rule engine can miss unfamiliar wording and
does not resolve dates, attribution, or all kinds of negation.

### Initial engine comparison

Use local UTF-8 TSV files outside the repository, with one label and original
headline per row, separated by a tab (no header). Keep the training examples
and the manually labeled test examples separate:

```sh
cargo build --locked --example evaluate_leadership
/usr/bin/time -l target/debug/examples/evaluate_leadership rules /path/to/train.tsv /path/to/test.tsv
/usr/bin/time -l target/debug/examples/evaluate_leadership model /path/to/train.tsv /path/to/test.tsv
```

The macOS time invocation reports peak RSS for the whole evaluator process.
The evaluator also reports prediction time, mismatched rows and a confusion
matrix. The model is add-one-smoothed multinomial naive Bayes over word counts;
it abstains when no known words appear or its top two scores are within 2:1 odds.

Pilot: 18 authored training examples and 19 separately authored and manually
labeled test examples, all synthetic English headlines. No historical
observation period and no external news data. The split holds out entire
examples, including several paraphrases, but is not an independent real-news
benchmark.

| Label | Test examples | Rules correct | Model correct |
| --- | ---: | ---: | ---: |
| Dismissal | 3 | 2 | 2 |
| Voluntary departure | 3 | 2 | 3 |
| Appointment | 3 | 2 | 0 |
| Reappointment | 3 | 2 | 2 |
| Unrelated | 3 | 3 | 1 |
| Uncertain | 4 | 4 | 3 |
| Total | 19 | 15 | 11 |

The rules missed one paraphrase per event class: removal, choosing to leave,
promotion into an executive role, and mandate renewal. The model abstained
on six otherwise classifiable headlines, read a mandate renewal as a new
appointment, and read a denial as a dismissal. The rules returned uncertainty
on 4/19 examples, versus 9/19 for the model.

Select the rules for this pilot: more correct labels, no mistaken positive
labels on this set, and no learned weights or runtime dependency. One macOS
debug run measured 698 µs for 19 rule predictions versus 250 µs for the model
(excluding training); process peak RSS was about 9.8 versus 10.0 MiB. These
single-run figures do not establish a production performance ranking.

### Grouped archive pilot

A separate English-language archive pilot used 12 hand-labeled training
passages from 7 groups and 11 test passages from 6 disjoint groups. Sources
included SEC filings, corporate press rooms and archived reporting from
2011–2026. The local annotation manifest records the excerpt, URL, label
and event group. Repeated coverage, syndicated copies and multiple facts
from one succession episode stayed in one split; both group and source-URL
overlap were checked before evaluation. The corpus is not tracked in Git.

These counts are per passage, not per unique event. FP means a prediction
of that label for a different reference label; FN means a reference passage
with that label that was predicted differently. “As uncertain” is counted
within each reference row (and is a correct result for the uncertain row).

| Reference label | Support | Rules FP | Rules FN | Rules as uncertain | Model FP | Model FN | Model as uncertain |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Dismissal | 3 | 0 | 3 | 1 | 2 | 2 | 2 |
| Voluntary departure | 1 | 0 | 1 | 0 | 1 | 1 | 1 |
| Appointment | 1 | 0 | 1 | 1 | 0 | 1 | 0 |
| Reappointment | 3 | 0 | 3 | 1 | 0 | 3 | 2 |
| Unrelated | 2 | 5 | 1 | 1 | 0 | 2 | 1 |
| Uncertain | 1 | 4 | 0 | 1 | 6 | 0 | 1 |

Both scored 2/11. The rules emitted no positive event labels, missing all
eight confirmed event passages, and returned uncertainty 5/11 times. The model
caught one dismissal, issued three false event labels (two dismissals and
one voluntary departure), and returned uncertainty 7/11 times. Both missed
all three returns. This small, deliberately difficult sample includes passages
whose correct label depends on the wider source context. It is not a production
accuracy estimate. Keep the rules unchanged as the baseline.

### GPU-trained comparison

The original benchmark stays unchanged: 38 headlines, 33 event groups.
Ten rows from nine groups have a short reviewed source passage, covering all
six labels. Compare with and without passages on those same ten rows; their
availability-selected subset is not representative of the full benchmark.

Training used 33 rows from 31 groups: 18 synthetic examples, five eligible
older archive examples and ten new examples in a local
[#22](https://github.com/oxiaecom/anomaly-trader/issues/22) training slice.
The additional records come from SEC filings and public archives, with URLs
and event groups recorded locally. Comtech, Starbucks's 2022 succession and
Tesla's CEO-search denial were excluded from training as entire episodes,
including reports with different URLs. Data and weights remain outside Git.

The experimental model is a 12,294-parameter linear model over hashed word
unigrams and bigrams, trained on an Apple M4 Pro GPU with MLX 0.32.5. Both
input views are presented during training; the same weights and fixed 0.55
abstention threshold apply in every test. Re-run with local UTF-8 TSV files
whose header has `group`, `url`, `label`, `headline` and `passage`:

```sh
cargo build --locked --example evaluate_leadership
uv run --no-project --with mlx==0.32.5 python scripts/evaluate-leadership-gpu.py \
  target/debug/examples/evaluate_leadership \
  /path/to/train.tsv /path/to/benchmark-with-passages.tsv /path/to/weights.safetensors
```

Each triple is **false positives / false negatives / predictions of uncertain
on rows with this reference label**. The script also prints confusion matrices.

| Label | Rules: all headlines | GPU: all headlines | Rules: paired, headline only | GPU: paired, headline only | Rules: paired, with passage | GPU: paired, with passage |
| --- | --- | --- | --- | --- | --- | --- |
| Dismissal | 0 / 6 / 0 | 1 / 6 / 4 | 0 / 2 / 0 | 1 / 2 / 2 | 0 / 2 / 1 | 2 / 1 / 0 |
| Voluntary departure | 0 / 6 / 0 | 1 / 5 / 3 | 0 / 2 / 0 | 0 / 2 / 0 | 0 / 2 / 1 | 0 / 2 / 1 |
| Appointment | 0 / 6 / 0 | 11 / 1 / 1 | 0 / 1 / 0 | 4 / 0 / 0 | 0 / 1 / 1 | 4 / 0 / 0 |
| Reappointment | 0 / 6 / 0 | 1 / 5 / 0 | 0 / 3 / 0 | 1 / 2 / 0 | 0 / 3 / 0 | 0 / 2 / 0 |
| Unrelated | 31 / 0 / 0 | 3 / 3 / 0 | 9 / 0 / 0 | 0 / 1 / 0 | 6 / 0 / 0 | 0 / 1 / 0 |
| Uncertain | 0 / 7 / 1 | 8 / 5 / 3 | 0 / 1 / 0 | 2 / 1 / 0 | 3 / 1 / 0 | 1 / 1 / 0 |

On all headlines: rules 7/38 correct, one abstention, no event predictions;
GPU model 13/38, 11 abstentions and 14 false event labels. On the paired
subset, adding passages moved the model from 2/10 to 3/10 with six false
event labels in both modes. The rules stayed at 1/10. Keep the experimental
model out of the production path: higher recall came with false signals.

The integration test uses synthetic RSS and isolated SQLite, exercises
retry and distinct source IDs, and checks evidence from an imported title
and from a caller-supplied passage. It does not require a live feed.

## Checks

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
npm run types:check
npm run check
npm run build
```

See [CONTRIBUTING.md](CONTRIBUTING.md) for the issue and pull request workflow. The Laravel starter includes its [MIT license notice](LICENSE.md).

### Research news feeds

The [starter catalogue](src/services/news/catalogue.json) contains 100 public
RSS and Atom endpoints. Multiple feeds from one publisher are separate sources;
topic feeds can overlap. Run the verifier to see which endpoints are usable
from your network and the date range and timestamp precision actually observed:

```sh
cargo run -- research:import-news --verify
cargo run -- research:import-news --verify --from 2024-01-02 --through 2024-01-04
```

To build a dataset outside Git, use a fresh SQLite database and run migrations.
For example, from a configured checkout:

```sh
news_dir="$(mktemp -d)"
export DATABASE_URL="sqlite://${news_dir}/news.sqlite?mode=rwc"
cargo run -- migrate
cargo run -- research:import-news --source techcrunch --from 2024-01-02 --through 2024-01-04
cargo run -- research:import-news --source techcrunch
```

Omit `--source` to import the whole catalogue. Dates are inclusive UTC days;
a date-range import skips sources without a supported archive, rather than
presenting recent feed entries as historical coverage. A nonzero exit status
reports one or more source failures; successful sources and pages stay stored.
Retry a failed source with `--source` and repeat the original date options if
applicable. Use `--catalogue path/to/catalogue.json` to use your own source keys,
publisher names and official HTTPS feed URLs. An optional `wordpress_archive`
points to the publisher's WordPress posts API endpoint. Keep the source keys
stable between imports.

Records in `source_records` are independent of research events. The first
retrieval timestamp and acquisition method (`live` or `archive`) are retained
when the source key and entry ID or normalized URL match. URL matching ignores
fragments and known tracking parameters (including `utm_*`); other query
parameters and the original article reference are retained. A later import
can fill in missing publication metadata or upgrade a date-only value to a
timestamp without changing when or how the item first arrived. `published_at` is
only set when a publication instant is known. Date-only values are stored in
`publication_date`; a missing publication date stays null. Atom's update
timestamp is not a publication timestamp. The importer does not store article
bodies or summaries; a public feed URL does not grant redistribution rights.
A successful archive request shows what the endpoint returned for that
window, not that its historical index is complete or that items were available
to the researcher at their publication time.

Verification on 2026-12-10: 100 of 100 live feeds returned usable entries.
The initial archive run for 2024-01-02 through 2024-01-04 UTC observed:

| Source | Observed dates (UTC) | Records | Publication precision |
| --- | --- | ---: | --- |
| NASA | 2024-01-03 to 2024-01-04 | 18 | 18 with timestamps |
| TechCrunch | 2024-01-02 to 2024-01-04 | 65 | 65 with timestamps |

The other 98 feeds have no configured archive route; historical coverage for
them was not verified.
