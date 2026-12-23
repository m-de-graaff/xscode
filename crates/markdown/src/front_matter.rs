#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn front_matter_is_between_two_marker_lines_at_the_start() {
        let text = "---\ntitle: Hello\n---\n\n# World";
        assert_eq!(split(text), Some(("title: Hello", 21)));
        assert_eq!(split("---  \r\na: 1\r\n---\r\nx"), Some(("a: 1", 18)));
        assert_eq!(split("---\n---\n"), Some(("", 8)));
        assert_eq!(split("\n---\na: 1\n---"), None);
        assert_eq!(split("---\ntitle: Hello\n\n# World"), None);
        assert_eq!(split("---\na: 1\n ---\n"), None);
    }

    #[test]
    fn every_kind_of_value_shows_as_in_vs_code() {
        let content = "text: a <b>\nnumber: 1.0\nyes: True\nnothing: ~\nquoted: \"1.0\"\n\
                       list: [a, b]\nempty: []\nmap:\n  a: 1\n  b:\n    - c\n";
        assert_eq!(
            table(content),
            "<table class=\"frontmatter\"><tbody>\
             <tr><th>text</th><td>a &lt;b&gt;</td></tr>\
             <tr><th>number</th><td>1</td></tr>\
             <tr><th>yes</th><td>true</td></tr>\
             <tr><th>nothing</th><td></td></tr>\
             <tr><th>quoted</th><td>1.0</td></tr>\
             <tr><th>list</th><td><ul><li>a</li><li>b</li></ul></td></tr>\
             <tr><th>empty</th><td></td></tr>\
             <tr><th>map</th><td><code>a: 1\nb:\n  - c</code></td></tr>\
             </tbody></table>\n"
        );
        assert_eq!(table(""), "");
        assert!(table("just text").contains("<th></th><td>just text</td>"));
    }

    #[test]
    fn yaml_that_cannot_be_read_says_why() {
        let html = table("foo: [unclosed");
        assert!(html.starts_with("<div class=\"frontmatter-error\"><strong>Failed to parse"));
        assert!(table("a: 1\na: 2").contains("Map keys must be unique"));
    }

    #[test]
    fn aliases_of_aliases_are_not_copied_without_end() {
        let mut content = "a0: &a0 [x, x, x, x, x, x, x, x, x, x]\n".to_owned();
        for level in 1..12 {
            let before = level - 1;
            let aliases = vec![format!("*a{before}"); 10].join(", ");
            content.push_str(&format!("a{level}: &a{level} [{aliases}]\n"));
        }
        assert!(table(&content).contains("too many values"));
        let deep = "[".repeat(5_000);
        assert!(table(&deep).contains("frontmatter-error"));
    }
}
