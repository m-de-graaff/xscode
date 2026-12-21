//! P24's "done when": searching a large repo never blocks the UI. A folder of 50,000 files is
//! searched as the window searches it: on other threads, the files found taken in every 100 ms.
//! The first files come long before the search ends, a cancelled search stops at once, and
//! what the window does with each 100 ms of results takes less than a frame. Slow to set up, so
//! it runs on request, in a release build:
//! `cargo test --release -p ui --lib large_search -- --ignored --nocapture`.

use std::collections::HashMap;
use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use search::{FileResult, FileSearchOptions, TextQuery, TextSearch};
use settings::{CollapseResults, SearchSortOrder, SearchViewMode, Settings};

use super::results::SearchResults;

const FOLDERS: usize = 500;
const FILES_PER_FOLDER: usize = 100;
/// One file in ten has the word, twice.
const EVERY: usize = 10;
const LINES: usize = 40;

/// The window's tick, and what it may spend in it: a frame.
const TICK: Duration = Duration::from_millis(100);
const FRAME: Duration = Duration::from_millis(16);
/// How soon the first files come, and how soon a cancelled search stops.
const FIRST_RESULTS: Duration = Duration::from_millis(250);
const STOP: Duration = Duration::from_millis(100);

fn folder() -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    let filler: String = (0..LINES)
        .map(|line| format!("    let value_{line} = compute(input, {line}); // some text\n"))
        .collect();
    for folder in 0..FOLDERS {
        let dir = root.path().join(format!("packages/p{folder}/src"));
        fs::create_dir_all(&dir).unwrap();
        for file in 0..FILES_PER_FOLDER {
            let text = if (folder + file) % EVERY == 0 {
                format!("fn needle() {{}}\n{filler}needle();\n")
            } else {
                filler.clone()
            };
            fs::write(dir.join(format!("f{file}.rs")), text).unwrap();
        }
    }
    root
}

fn search_of(root: &std::path::Path) -> TextSearch {
    let query = TextQuery::new("needle", false, false, false, true);
    TextSearch::new(
        query,
        Some(root.to_owned()),
        FileSearchOptions::new(&Settings::default()),
    )
}

#[test]
#[ignore = "builds a folder of 50,000 files: run with --release --ignored"]
fn a_search_of_fifty_thousand_files_never_holds_the_window_for_a_frame() {
    let root = folder();
    let expected = FOLDERS * FILES_PER_FOLDER / EVERY;

    // As `run_search_in`: the search adds to a batch that the window takes every tick.
    let batch: Arc<Mutex<Vec<FileResult>>> = Arc::default();
    let found = batch.clone();
    let cancel = Arc::new(AtomicBool::new(false));
    let stop = cancel.clone();
    let search = search_of(root.path());
    let started = Instant::now();
    let searching = thread::spawn(move || {
        let add = move |file: FileResult| found.lock().unwrap().push(file);
        search::search_text(&search, &[], &stop, &add).unwrap()
    });
    let mut results = SearchResults::new(Some(root.path().to_owned()));
    let mut first = None;
    let mut slowest = Duration::ZERO;
    let mut ticks = 0;
    loop {
        let ended = searching.is_finished();
        let files = std::mem::take(&mut *batch.lock().unwrap());
        if first.is_none() && !files.is_empty() {
            first = Some(started.elapsed());
        }
        // What the window does with a tick's files: takes them, and works out the rows to draw.
        let work = Instant::now();
        for file in files {
            results.add(file);
        }
        let added = work.elapsed();
        let tree = Instant::now();
        let _ = results.rows(
            SearchViewMode::Tree,
            SearchSortOrder::Default,
            CollapseResults::Auto,
            &HashMap::new(),
        );
        let tree = tree.elapsed();
        let list = Instant::now();
        let rows = results.rows(
            SearchViewMode::List,
            SearchSortOrder::Default,
            CollapseResults::Auto,
            &HashMap::new(),
        );
        let list = list.elapsed();
        // A draw lays out the rows of one view: the slower is the one that counts.
        let took = added + tree.max(list);
        slowest = slowest.max(took);
        ticks += 1;
        assert!(!rows.is_empty() || results.is_empty());
        if ended {
            break;
        }
        thread::sleep(TICK);
    }
    let summary = searching.join().unwrap();
    let total = started.elapsed();
    let first = first.unwrap();
    println!(
        "{} files, {} matches in {total:?}; first files after {first:?}; {ticks} ticks, the slowest {slowest:?}",
        results.file_count(),
        results.match_count(),
    );
    assert_eq!(results.file_count(), expected);
    assert_eq!(results.match_count(), expected * 2);
    assert!(!summary.limit_hit && !summary.cancelled);
    assert!(
        first < FIRST_RESULTS,
        "the first files came after {first:?}"
    );
    assert!(slowest < FRAME, "a tick took {slowest:?}");

    // A new search stops the last at once.
    let cancel = Arc::new(AtomicBool::new(false));
    let stop = cancel.clone();
    let search = search_of(root.path());
    let searching = thread::spawn(move || search::search_text(&search, &[], &stop, &|_| {}));
    thread::sleep(Duration::from_millis(20));
    let asked = Instant::now();
    cancel.store(true, Ordering::Relaxed);
    let summary = searching.join().unwrap().unwrap();
    let stopped = asked.elapsed();
    println!("stopped {stopped:?} after it was cancelled");
    assert!(summary.cancelled || stopped < STOP);
    assert!(
        stopped < STOP,
        "it stopped {stopped:?} after it was cancelled"
    );
}
