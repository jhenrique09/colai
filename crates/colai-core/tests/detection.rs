//! Labeled corpus for the detector: `corpus/markdown/*` must convert, `corpus/plain/*`
//! must not. Add a file here for every false positive/negative found in real use.

use std::fs;
use std::path::Path;

use colai_core::{Sensitivity, detect};

fn load(dir: &str) -> Vec<(String, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/corpus")
        .join(dir);
    let mut files: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "txt"))
        .collect();
    files.sort();
    files
        .into_iter()
        .map(|p| {
            (
                p.file_name().unwrap().to_string_lossy().into_owned(),
                fs::read_to_string(&p).unwrap(),
            )
        })
        .collect()
}

fn errors(sensitivity: Sensitivity) -> (Vec<String>, Vec<String>) {
    let false_negatives = load("markdown")
        .into_iter()
        .filter(|(_, text)| !detect(text).is_markdown(sensitivity))
        .map(|(name, text)| format!("{name}: {:?}", detect(&text)))
        .collect();
    let false_positives = load("plain")
        .into_iter()
        .filter(|(_, text)| detect(text).is_markdown(sensitivity))
        .map(|(name, text)| format!("{name}: {:?}", detect(&text)))
        .collect();
    (false_negatives, false_positives)
}

#[test]
fn medium_sensitivity_classifies_whole_corpus() {
    let (fneg, fpos) = errors(Sensitivity::Medium);
    assert!(
        fneg.is_empty() && fpos.is_empty(),
        "false negatives: {fneg:#?}\nfalse positives: {fpos:#?}"
    );
}

#[test]
fn low_sensitivity_never_has_false_positives() {
    let (_, fpos) = errors(Sensitivity::Low);
    assert!(fpos.is_empty(), "{fpos:#?}");
}

#[test]
fn high_sensitivity_never_has_false_negatives() {
    let (fneg, _) = errors(Sensitivity::High);
    assert!(fneg.is_empty(), "{fneg:#?}");
}
