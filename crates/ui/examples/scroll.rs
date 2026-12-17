//! Scrolls 10,000 lines for 10 seconds and prints how even the frames were. Keep the window in
//! view: `cargo run --release -p ui --example scroll`.

use std::sync::Arc;
use std::time::Duration;

fn main() {
    let lines: Vec<String> = (1..=10_000)
        .map(|n| {
            let indent = "\t".repeat(n % 5);
            let code = format!("let value_{n} = compute(&items[{n}], \"entry {n}\");");
            // Different lengths, and a blank line now and then, as in real code.
            match n % 7 {
                0 => String::new(),
                1 => format!("{indent}{code} // {code}"),
                _ => format!("{indent}{code}"),
            }
        })
        .collect();
    ui::run(
        Arc::new(backend::LocalBackend),
        ui::RunOptions {
            // Not the real one: a test must not move the app's window.
            user_data_dir: Some(std::env::temp_dir().join("xscode-scroll-test")),
            scroll_test: Some((lines.join("\n"), Duration::from_secs(10))),
            ..Default::default()
        },
    );
}
