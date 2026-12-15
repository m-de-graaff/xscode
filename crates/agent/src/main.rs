/// One line that says which agent build is running, and where.
fn banner() -> String {
    format!(
        "agent {} on {} {}",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH
    )
}

fn main() {
    println!("{}", banner());
}

#[cfg(test)]
mod tests {
    use super::banner;

    #[test]
    fn banner_names_version_os_and_arch() {
        let expected = format!(
            "agent {} on {} {}",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            std::env::consts::ARCH
        );
        assert_eq!(banner(), expected);
    }
}

fn  unused( ) {}
