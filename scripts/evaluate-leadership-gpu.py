"""Evaluate a small MLX classifier and the frozen Rust rules on grouped local TSVs."""

import argparse
import csv
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tempfile

import mlx.core as mx
import mlx.nn as nn
import mlx.optimizers as optim

LABELS = ("dismissal", "voluntary_departure", "appointment", "reappointment", "unrelated", "uncertain")
FEATURES = 2048


def read_rows(path):
    with path.open(encoding="utf-8", newline="") as source:
        rows = list(csv.DictReader(source, delimiter="\t"))
    if not rows or any(not all(row[key] for key in ("group", "url", "label", "headline")) for row in rows):
        raise ValueError(f"Expected nonempty group, url, label, headline and passage columns in {path}")
    for row in rows:
        if row["label"] not in LABELS or any("\t" in row[key] or "\n" in row[key] for key in ("headline", "passage")):
            raise ValueError(f"Invalid label or multiline text in {path}")
    return rows


def features(row, use_passage):
    vector = [0.0] * FEATURES
    fields = [row["headline"]]
    if use_passage and row["passage"]:
        fields.append(row["passage"])
    for text in fields:
        words = re.findall(r"[a-z]+", text.lower())
        terms = words + [f"{left} {right}" for left, right in zip(words, words[1:])]
        for term in terms:
            bucket = int.from_bytes(hashlib.blake2s(term.encode(), digest_size=4).digest(), "little") % FEATURES
            vector[bucket] = 1.0
    return vector


def train(training):
    mx.random.seed(16)
    model = nn.Linear(FEATURES, len(LABELS))
    optimizer = optim.AdamW(learning_rate=0.02, weight_decay=0.05)
    inputs = mx.array([features(row, use_passage) for row in training for use_passage in (False, True)])
    labels = mx.array([LABELS.index(row["label"]) for row in training for _ in range(2)])

    def loss(model):
        return nn.losses.cross_entropy(model(inputs), labels, reduction="mean")

    value_and_grad = nn.value_and_grad(model, loss)
    for _ in range(80):
        value, gradients = value_and_grad(model)
        optimizer.update(model, gradients)
        mx.eval(value, model.parameters(), optimizer.state)
    return model, value.item()


def predict(model, rows, use_passage):
    scores = mx.softmax(model(mx.array([features(row, use_passage) for row in rows])), axis=-1)
    return [max(range(len(row)), key=row.__getitem__) if max(row) >= 0.55 else LABELS.index("uncertain")
            for row in scores.tolist()]


def confusion(expected, predicted):
    matrix = [[0] * len(LABELS) for _ in LABELS]
    for actual, prediction in zip(expected, predicted, strict=True):
        matrix[actual][prediction] += 1
    return matrix


def rules(binary, rows, use_passage):
    with tempfile.TemporaryDirectory() as directory:
        path = Path(directory) / "test.tsv"
        lines = [[row["label"], row["headline"]] for row in rows]
        if use_passage:
            for line, row in zip(lines, rows, strict=True):
                line.append(row["passage"])
        path.write_text("".join("\t".join(line) + "\n" for line in lines), encoding="utf-8")
        output = subprocess.check_output([binary, "rules", "/dev/null", path], text=True)
    return [json.loads(next(line.partition(": ")[2] for line in output.splitlines()
                            if line.startswith(f"{label}: ["))) for label in LABELS]


def summarize(matrix):
    return {
        label: {
            "support": sum(matrix[index]),
            "false_positives": sum(row[index] for row in matrix) - matrix[index][index],
            "false_negatives": sum(matrix[index]) - matrix[index][index],
            "predicted_uncertain": matrix[index][-1],
        }
        for index, label in enumerate(LABELS)
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("rules_binary", type=Path)
    parser.add_argument("train", type=Path)
    parser.add_argument("test", type=Path)
    parser.add_argument("weights", type=Path, help="Destination outside the repository, ending in .safetensors")
    args = parser.parse_args()
    if args.weights.resolve().is_relative_to(Path(__file__).resolve().parents[1]):
        parser.error("Store weights outside the repository")
    training = read_rows(args.train)
    test = read_rows(args.test)
    for key in ("group", "url", "headline"):
        overlap = {row[key] for row in training} & {row[key] for row in test}
        if overlap:
            parser.error(f"Overlapping train/test {key}: {sorted(overlap)}")
    if {row["label"] for row in training} != set(LABELS):
        parser.error("Training must include every label")
    paired = [row for row in test if row["passage"]]
    if not paired:
        parser.error("Test set has no passages for the paired comparison")
    if not mx.metal.is_available():
        parser.error("An Apple Metal GPU is required; no CPU fallback")
    mx.set_default_device(mx.gpu)
    model, final_loss = train(training)
    model.save_weights(str(args.weights))
    result = {
        "device": str(mx.default_device()),
        "gpu": mx.device_info(),
        "parameters": FEATURES * len(LABELS) + len(LABELS),
        "features": FEATURES,
        "epochs": 80,
        "final_training_loss": final_loss,
        "train_rows": len(training),
        "train_groups": len({row["group"] for row in training}),
        "test": {},
    }
    for name, subset, use_passage in (
        ("all_headlines", test, False),
        ("paired_headlines", paired, False),
        ("paired_headlines_and_passages", paired, True),
    ):
        expected = [LABELS.index(row["label"]) for row in subset]
        matrices = {
            "rules": rules(args.rules_binary, subset, use_passage),
            "gpu_model": confusion(expected, predict(model, subset, use_passage)),
        }
        result["test"][name] = {
            "rows": len(subset),
            "groups": len({row["group"] for row in subset}),
            **{engine: {"confusion": matrix, "metrics": summarize(matrix)}
               for engine, matrix in matrices.items()},
        }
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
