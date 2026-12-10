use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Label {
    Dismissal,
    VoluntaryDeparture,
    Appointment,
    Reappointment,
    Unrelated,
    Uncertain,
}

#[derive(Debug, Serialize)]
pub struct Classification<'a> {
    pub source_record_id: u64,
    pub classifier_version: &'static str,
    pub label: Label,
    pub evidence: Option<&'a str>,
    pub company: Option<&'a str>,
    pub person: Option<&'a str>,
    pub role: Option<&'a str>,
}

const CUES: &[(Label, &[&str])] = &[
    (Label::Dismissal, &["fired", "dismissed", "terminated", "ousted"]),
    (Label::VoluntaryDeparture, &["resigned", "stepped down", "retired"]),
    (Label::Appointment, &["appointed", "named", "hired"]),
    (Label::Reappointment, &["reappointed", "reelected", "re-elected"]),
];
const ROLES: &[&str] = &[
    "ceo",
    "cfo",
    "coo",
    "cto",
    "chair",
    "chairperson",
    "director",
    "chief executive officer",
    "chief financial officer",
];
const QUALIFIERS: &[&str] = &[
    "may",
    "will",
    "would",
    "allegedly",
    "speculation",
    "historically",
    "last month",
    "without confirmation",
    "might",
    "could",
    "rumor",
    "rumors",
    "rumoured",
    "denied",
    "denies",
    "not",
    "previously",
    "ago",
    "last year",
    "former",
    "reportedly",
    "unconfirmed",
    "expected",
    "if",
];

/// Classify an imported headline, optionally with an original source passage
/// supplied by the caller. Older source records without text are not classified.
pub fn classify_record<'a>(
    record: &'a crate::models::SourceRecord,
    passage: Option<&'a str>,
) -> Option<Classification<'a>> {
    let headline = record.title.as_deref().filter(|text| !text.trim().is_empty());
    let passage = passage.filter(|text| !text.trim().is_empty());
    match (headline, passage) {
        (Some(headline), Some(passage)) => Some(classify(record.id, &[headline, passage])),
        (Some(text), None) | (None, Some(text)) => Some(classify(record.id, &[text])),
        (None, None) => None,
    }
}

/// Classify one English-language source record without writing or merging records.
/// Supply the original text as separate passages (e.g. headline and summary).
/// Evidence borrows the exact input passage; entity fields are populated only
/// for supported headline structures. Ambiguous and conflicting signals abstain.
pub fn classify<'a>(source_record_id: u64, passages: &[&'a str]) -> Classification<'a> {
    let mut result = Classification {
        source_record_id,
        classifier_version: "leadership-rules-v1",
        label: Label::Unrelated,
        evidence: None,
        company: None,
        person: None,
        role: None,
    };

    let mut qualification = None;
    for &passage in passages {
        let words = normalize(passage);
        let mut candidates = CUES.iter().filter(|(_, cues)| contains_any(&words, cues));
        let Some(&(label, cues)) = candidates.next() else {
            if contains_any(&words, QUALIFIERS) {
                qualification = Some(passage);
            }
            continue;
        };

        if candidates.next().is_some()
            || !supports_leadership_change(&words, label, cues)
            || contains_any(&words, QUALIFIERS)
            || (result.label != Label::Unrelated && result.label != label)
        {
            result.label = Label::Uncertain;
            result.evidence = Some(passage);
            break;
        }

        if result.evidence.is_none() {
            result.label = label;
            result.evidence = Some(passage);
        }
    }

    if let Some(passage) = qualification
        && result.label != Label::Unrelated
    {
        result.label = Label::Uncertain;
        result.evidence = Some(passage);
    }

    if let Some(evidence) = result.evidence.filter(|_| result.label != Label::Uncertain) {
        (result.company, result.person, result.role) = entities(evidence, result.label);
    }

    result
}

fn normalize(text: &str) -> String {
    text.split(|character: char| !character.is_alphanumeric() && character != '-')
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn contains_any(words: &str, phrases: &[&str]) -> bool {
    let padded = format!(" {words} ");
    phrases.iter().any(|phrase| padded.contains(&format!(" {phrase} ")))
}

fn supports_leadership_change(words: &str, label: Label, cues: &[&str]) -> bool {
    let padded = format!(" {words} ");
    ROLES.iter().any(|role| {
        cues.iter().any(|cue| match label {
            Label::Dismissal => {
                ["", "its ", "the "]
                    .iter()
                    .any(|article| padded.contains(&format!(" {cue} {article}{role} ")))
                    || padded.contains(&format!(" {role} was {cue} "))
            }
            Label::VoluntaryDeparture => {
                padded.contains(&format!(" {role} {cue} "))
                    || padded
                        .split_once(&format!(" {role} of "))
                        .is_some_and(|(_, tail)| tail.contains(&format!(" {cue} ")))
            }
            Label::Appointment | Label::Reappointment => padded
                .split_once(&format!(" {cue} "))
                .is_some_and(|(_, tail)| tail.contains(&format!(" as {role} "))),
            Label::Unrelated | Label::Uncertain => false,
        })
    })
}

fn entities(evidence: &str, label: Label) -> (Option<&str>, Option<&str>, Option<&str>) {
    let headline = evidence.trim().trim_end_matches('.');
    let separators: &[&str] = match label {
        Label::Appointment => &[" appointed ", " named ", " hired "],
        Label::Reappointment => &[" reappointed ", " reelected ", " re-elected "],
        _ => &[],
    };

    if let Some((company, rest)) = separators.iter().find_map(|separator| headline.split_once(separator))
        && let Some((person, role)) = rest.rsplit_once(" as ")
        && !company.is_empty()
        && !person.is_empty()
        && ROLES.contains(&normalize(role).as_str())
    {
        return (Some(company), Some(person), Some(role));
    }

    (None, None, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_and_preserves_evidence() {
        for (headline, expected) in [
            ("Aster Works fired its CEO", Label::Dismissal),
            ("The CEO of Birch Labs resigned", Label::VoluntaryDeparture),
            ("Cedar appointed Ana Vale as CFO", Label::Appointment),
            ("Dune reappointed Ivo Park as chair", Label::Reappointment),
            ("Elm opened a new warehouse", Label::Unrelated),
            ("Fern denied that its CEO resigned", Label::Uncertain),
            ("Grove may appoint a CEO", Label::Unrelated),
            ("Holt may have fired its CEO", Label::Uncertain),
            ("Kite CEO fired a consultant", Label::Uncertain),
            ("Iris appointed its CEO last year", Label::Uncertain),
        ] {
            let result = classify(17, &[headline]);
            assert_eq!(result.label, expected, "{headline}");
            assert_eq!(result.source_record_id, 17);
            assert_eq!(result.evidence, (expected != Label::Unrelated).then_some(headline));
        }
    }

    #[test]
    fn baseline_does_not_promote_denial_or_someone_elses_dismissal() {
        for text in [
            "Aster denied that it fired its CEO",
            "The CEO fired the executive assistant",
        ] {
            let result = classify(21, &[text]);
            assert_eq!(result.label, Label::Uncertain);
            assert_eq!(result.evidence, Some(text));
            assert_eq!(result.person, None);
        }
    }

    #[test]
    fn baseline_misses_a_return_without_a_reappointment_cue() {
        let result = classify(22, &["Ana Vale returns as CEO of Aster"]);
        assert_eq!(result.label, Label::Unrelated);
        assert_eq!(result.evidence, None);
    }

    #[test]
    fn extracts_only_supported_entities_and_abstains_on_conflict() {
        let headline = "Cedar appointed Ana Vale as CFO";
        let result = classify(18, &[headline]);
        assert_eq!(result.company, Some("Cedar"));
        assert_eq!(result.person, Some("Ana Vale"));
        assert_eq!(result.role, Some("CFO"));
        let conflict = classify(19, &[headline, "Cedar denies the report"]);
        assert_eq!(conflict.label, Label::Uncertain);
        assert_eq!(conflict.person, None);
    }
}
