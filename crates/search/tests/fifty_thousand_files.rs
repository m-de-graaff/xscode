//! P23's "done when": Ctrl+P finds files in a 50k-file repo instantly. A folder of 50,000 files
//! is listed once, in the background, and then each search of it takes less than a frame or
//! three. Slow to set up, so it runs on request, in a release build:
//! `cargo test --release -p search --test fifty_thousand_files -- --ignored --nocapture`.

use std::fs;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use fuzzy::prepare_query;
use search::{FileIndex, FileSearchOptions, MAX_FILE_RESULTS};
use settings::Settings;

const FOLDERS: usize = 500;
const FILES_PER_FOLDER: usize = 100;
const WORDS: [&str; 10] = [
    "parser", "render", "widget", "buffer", "layout", "theme", "editor", "search", "socket",
    "config",
];

/// How long one search may take: about three frames.
const SEARCH_BUDGET: Duration = Duration::from_millis(50);

#[test]
#[ignore = "builds a folder of 50,000 files: run with --release --ignored"]
fn a_search_of_fifty_thousand_files_takes_less_than_three_frames() {
    let root = tempfile::tempdir().unwrap();
    for folder in 0..FOLDERS {
        let dir = root.path().join(format!(
            "packages/{}_{folder}/src",
            WORDS[folder % WORDS.len()]
        ));
        fs::create_dir_all(&dir).unwrap();
        for file in 0..FILES_PER_FOLDER {
            let word = WORDS[(folder + file) % WORDS.len()];
            fs::write(dir.join(format!("{word}_{file}.rs")), "").unwrap();
        }
    }
    let options = FileSearchOptions::new(&Settings::default());
    let cancel = AtomicBool::new(false);

    let started = Instant::now();
    let index = FileIndex::build(root.path(), &options, &cancel);
    println!("listed {} files in {:?}", index.len(), started.elapsed());
    assert_eq!(index.len(), FOLDERS * FILES_PER_FOLDER);

    for text in [
        "parser_42",
        "rndr",
        "packages/theme_5/src/config_7.rs",
        "wdgt 99",
        "zzz",
    ] {
        let query = prepare_query(text);
        // The first search warms the threads up; the second is the one typing waits for.
        index.search(&query, MAX_FILE_RESULTS, &cancel);
        let started = Instant::now();
        let found = index.search(&query, MAX_FILE_RESULTS, &cancel);
        let took = started.elapsed();
        println!("{text:?}: {} results in {took:?}", found.len());
        assert!(took < SEARCH_BUDGET, "{text:?} took {took:?}");
    }
}
