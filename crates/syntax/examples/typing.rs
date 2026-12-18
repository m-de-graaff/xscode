//! Whether highlighting keeps up while typing in a 5,000-line file. Each keystroke costs the UI
//! thread the edit of the tree and the highlights of the lines in view, which must fit in a frame
//! at 60 Hz. The parse runs on another thread and must be done before the next keystroke of a
//! fast typist, 80 ms later (150 words a minute): then the colors are never more than one
//! keystroke behind.
//!
//! Run: `cargo run --release -p syntax --example typing`

use std::time::{Duration, Instant};

use buffer::{Edit, Eol, Range, TextBuffer, TextChange};
use syntax::{Language, Syntax};

const LINES: usize = 5_000;
const FRAME: Duration = Duration::from_micros(16_667);
const KEYSTROKE: Duration = Duration::from_millis(80);
/// What is typed: a line of code, then Enter, five times over.
const TYPED: &str = "let total = values.iter().map(|v| v * 2).sum::<u32>();\n";
const VIEW_LINES: usize = 60;

fn main() {
    let rust = include_str!("../../editor/src/editor.rs");
    let typescript = "export class Point<T extends number> {\n  constructor(private readonly x: T, \
                      public y: T) {}\n  /** The length. */\n  length(): number {\n    return \
                      Math.sqrt(this.x * this.x + this.y * this.y); // root\n  }\n}\nconst p = \
                      new Point(3, 4);\nconsole.log(`length: ${p.length()}`);\n";
    let mut kept_up = true;
    for (language, sample) in [(Language::Rust, rust), (Language::TypeScript, typescript)] {
        kept_up &= measure(language, &repeat_to_lines(sample, LINES));
    }
    println!("{}", if kept_up { "keeps up" } else { "FALLS BEHIND" });
}

fn repeat_to_lines(sample: &str, lines: usize) -> String {
    sample
        .lines()
        .cycle()
        .take(lines)
        .collect::<Vec<_>>()
        .join("\n")
}

/// Types into the middle of the text. Returns whether it kept up.
fn measure(language: Language, text: &str) -> bool {
    let mut buffer = TextBuffer::new(text, Eol::Lf);
    let mut syntax = Syntax::new(language);
    let start = Instant::now();
    let job = syntax.parse_job(&buffer).expect("a first parse");
    syntax.parsed(job.run());
    let first = start.elapsed();

    let (mut line, mut column) = (LINES / 2, 1);
    let (mut ui, mut parse) = (Vec::new(), Vec::new());
    for _ in 0..5 {
        for c in TYPED.chars() {
            let at = Range::new(line, column, line, column);
            let applied = buffer
                .apply_edits(&[Edit::new(at, c.to_string())])
                .expect("an edit in the text");
            let changes: Vec<TextChange> = applied.into_iter().map(|edit| edit.change).collect();
            if c == '\n' {
                (line, column) = (line + 1, 1);
            } else {
                column += 1;
            }

            let start = Instant::now();
            syntax.edited(&buffer, &changes);
            let job = syntax.parse_job(&buffer).expect("a parse after an edit");
            let mut spent = start.elapsed();

            let start = Instant::now();
            let parsed = job.run();
            parse.push(start.elapsed());

            let start = Instant::now();
            syntax.parsed(parsed);
            let top = line.saturating_sub(VIEW_LINES / 2).max(1);
            std::hint::black_box(syntax.highlights(&buffer, top..top + VIEW_LINES));
            spent += start.elapsed();
            ui.push(spent);
        }
    }
    let ui = Times::of(ui);
    let parse = Times::of(parse);
    println!(
        "{language:?}, {LINES} lines, first parse {:.1} ms, {} keystrokes. UI thread: {ui}. \
         Parse: {parse}",
        ms(first),
        TYPED.len() * 5,
    );
    ui.worst < FRAME && parse.worst < KEYSTROKE
}

struct Times {
    median: Duration,
    p99: Duration,
    worst: Duration,
}

impl Times {
    fn of(mut times: Vec<Duration>) -> Times {
        times.sort();
        let at = |share: f64| times[((times.len() - 1) as f64 * share) as usize];
        Times {
            median: at(0.5),
            p99: at(0.99),
            worst: at(1.0),
        }
    }
}

impl std::fmt::Display for Times {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "median {:.2} ms, p99 {:.2} ms, worst {:.2} ms",
            ms(self.median),
            ms(self.p99),
            ms(self.worst)
        )
    }
}

fn ms(time: Duration) -> f64 {
    time.as_secs_f64() * 1000.0
}
