//! Compare the baseline and a multinomial naive Bayes model on local TSV examples.
use app::services::leadership::{Label, classify};
use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::fs;
use std::time::Instant;

const LABELS: [&str; 6] = [
    "dismissal",
    "voluntary_departure",
    "appointment",
    "reappointment",
    "unrelated",
    "uncertain",
];

#[derive(Default)]
struct Class {
    documents: usize,
    tokens: usize,
    counts: HashMap<String, usize>,
}

fn tokens(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|character: char| !character.is_alphabetic())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
}

fn examples(path: &str) -> Result<Vec<(usize, String)>, Box<dyn Error>> {
    fs::read_to_string(path)?
        .lines()
        .enumerate()
        .map(|(index, line)| {
            let (label, text) = line.split_once('\t').ok_or("expected label and text")?;
            let label = LABELS
                .iter()
                .position(|candidate| *candidate == label)
                .ok_or_else(|| format!("unknown label on row {}", index + 1))?;
            if text.trim().is_empty() {
                return Err("empty text".into());
            }
            Ok((label, text.to_owned()))
        })
        .collect()
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [mode, training_path, test_path] = args.as_slice() else {
        return Err("usage: evaluate_leadership <rules|model> <training.tsv> <test.tsv>".into());
    };
    let test = examples(test_path)?;
    if test.is_empty() {
        return Err("test set must not be empty".into());
    }

    let mut classes: [Class; 6] = Default::default();
    let mut vocabulary = HashSet::new();
    if mode == "model" {
        let training = examples(training_path)?;
        let test_text: HashSet<_> = test.iter().map(|(_, text)| text).collect();
        for (label, text) in training {
            if test_text.contains(&text) {
                return Err("training text occurs in test set".into());
            }
            let class = &mut classes[label];
            class.documents += 1;
            for token in tokens(&text) {
                vocabulary.insert(token.clone());
                *class.counts.entry(token).or_default() += 1;
                class.tokens += 1;
            }
        }
        if vocabulary.is_empty() || classes.iter().any(|class| class.documents == 0) {
            return Err("training needs tokens and examples of all six labels".into());
        }
    } else if mode != "rules" {
        return Err("expected rules or model".into());
    }

    let mut confusion = [[0; 6]; 6];
    let start = Instant::now();
    let predictions: Vec<_> = test
        .iter()
        .map(|(_, text)| {
            if mode == "model" {
                return predict(text, &classes, &vocabulary);
            }
            let passages: Vec<_> = text.split('\t').collect();
            match classify(0, &passages).label {
                Label::Dismissal => 0,
                Label::VoluntaryDeparture => 1,
                Label::Appointment => 2,
                Label::Reappointment => 3,
                Label::Unrelated => 4,
                Label::Uncertain => 5,
            }
        })
        .collect();
    println!("{mode}: {} predictions in {:?}", test.len(), start.elapsed());

    for (index, ((expected, _), predicted)) in test.iter().zip(predictions).enumerate() {
        confusion[*expected][predicted] += 1;
        if *expected != predicted {
            println!("row {}: {} -> {}", index + 1, LABELS[*expected], LABELS[predicted]);
        }
    }
    println!("actual/predicted: {}", LABELS.join(", "));
    for (label, counts) in LABELS.iter().zip(confusion) {
        println!("{label}: {counts:?}");
    }
    let uncertain: usize = confusion.iter().map(|row| row[5]).sum();
    println!("uncertain: {uncertain}/{}", test.len());
    Ok(())
}

fn predict(text: &str, classes: &[Class; 6], vocabulary: &HashSet<String>) -> usize {
    let words: Vec<_> = tokens(text).filter(|token| vocabulary.contains(token)).collect();
    let mut scores = classes
        .each_ref()
        .map(|class| {
            let denominator = (class.tokens + vocabulary.len()) as f64;
            (class.documents as f64).ln()
                + words
                    .iter()
                    .map(|word| {
                        let numerator = class.counts.get(word).copied().unwrap_or(0) + 1;
                        (numerator as f64 / denominator).ln()
                    })
                    .sum::<f64>()
        })
        .into_iter()
        .enumerate()
        .collect::<Vec<_>>();

    scores.sort_by(|left, right| right.1.total_cmp(&left.1));
    let [(best, score), (_, runner_up), ..] = scores.as_slice() else {
        unreachable!("six classes always produce six scores");
    };
    if words.is_empty() || score - runner_up < 2_f64.ln() {
        return 5;
    }
    *best
}
