//! What a drawing links to. `usvg`, which GPUI draws an SVG with, reads the file that an
//! `<image>` in it names, from any path: also one on another computer (`\\host\share\a.png`),
//! which Windows signs in to with the user's name. A browser loads nothing from outside of an
//! SVG that it shows as an image, so those links are taken out before it is drawn.

use std::collections::BTreeSet;

use usvg::roxmltree::{Attribute, Document, Node, ParsingOptions};

/// The drawing without links to anything outside of it.
pub fn without_outside_links(bytes: Vec<u8>) -> Result<Vec<u8>, String> {
    let text = String::from_utf8(bytes).map_err(|error| error.to_string())?;
    let links = outside_links(&text)?;
    if links.is_empty() {
        return Ok(text.into_bytes());
    }
    let mut out = text;
    // From the last, so that the places of the others stay right. A link in an entity that is
    // used twice is in the text once.
    for (start, end) in links.into_iter().rev() {
        if out.get(start..end).is_none() {
            return Err("A link that cannot be taken out".into());
        }
        out.replace_range(start..end, "");
    }
    if outside_links(&out)?.is_empty() {
        Ok(out.into_bytes())
    } else {
        Err("A link that cannot be taken out".into())
    }
}

/// Where the links to something outside of the drawing are in its text.
fn outside_links(text: &str) -> Result<BTreeSet<(usize, usize)>, String> {
    // As `usvg` reads it.
    let options = ParsingOptions {
        allow_dtd: true,
        ..ParsingOptions::default()
    };
    let document =
        Document::parse_with_options(text, options).map_err(|error| error.to_string())?;
    Ok(document
        .descendants()
        .flat_map(|node| node.attributes().map(move |link| (node, link)))
        .filter(|(node, link)| link.name() == "href" && is_outside(*node, link))
        .map(|(_, link)| (link.range_value().start, link.range_value().end))
        .collect())
}

fn is_outside(node: Node, link: &Attribute) -> bool {
    let value = link.value().trim();
    let data = value
        .get(..5)
        .is_some_and(|scheme| scheme.eq_ignore_ascii_case("data:"));
    // An `<image>` is never a part of the drawing itself.
    let inside = value.starts_with('#') && node.tag_name().name() != "image";
    !(value.is_empty() || data || inside)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SVG: &str =
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink""#;

    fn cleaned(rest: &str) -> String {
        let text = format!("{SVG}{rest}");
        String::from_utf8(without_outside_links(text.into_bytes()).unwrap()).unwrap()
    }

    #[test]
    fn links_to_files_and_pages_are_taken_out() {
        for link in [
            r"\\host\share\a.png",
            "//host/share/a.png",
            "C:/a.png",
            "a.png",
            "file://host/a.png",
            "https://example.com/a.png",
            "#/../a.png",
        ] {
            for name in ["href", "xlink:href"] {
                let out = cleaned(&format!(r#"><image {name}="{link}" width="1"/></svg>"#));
                assert_eq!(out, format!(r#"{SVG}><image {name}="" width="1"/></svg>"#));
            }
            let out = cleaned(&format!(
                r#"><filter><feImage href=" {link}"/></filter></svg>"#
            ));
            assert!(link.starts_with('#') || !out.contains(link), "{out}");
        }
    }

    #[test]
    fn links_in_entities_are_taken_out() {
        let entity = r#"<!DOCTYPE svg [<!ENTITY h "\\host\share"><!ENTITY i '<image xmlns="http://www.w3.org/2000/svg" &#104;ref="\\host\b.png"/>']>"#;
        let text = format!(r#"{entity}{SVG}><image href="&h;\a.png"/>&i;&i;</svg>"#);
        // Taken out, or not drawn at all.
        if let Ok(out) = without_outside_links(text.into_bytes()) {
            let out = String::from_utf8(out).unwrap();
            assert!(outside_links(&out).unwrap().is_empty(), "{out}");
        }
    }

    #[test]
    fn a_drawing_without_them_stays_as_it_is() {
        let rest = r##"><use href="#a"/><image href="data:image/png;base64,AA=="/></svg>"##;
        assert_eq!(cleaned(rest), format!("{SVG}{rest}"));
        assert!(without_outside_links(vec![0x1f, 0x8b, b'<', b's', b'v', b'g']).is_err());
    }
}
