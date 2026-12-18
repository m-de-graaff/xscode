//! Language ids by file name and first line. The first tests port VS Code 1.150.0's
//! `src/vs/editor/test/common/services/languagesAssociations.test.ts` (MIT, Copyright (c)
//! Microsoft Corporation), with language ids where it checks mime types; the last ones check the
//! table of VS Code's own languages.

use syntax::{Association, LanguageIds, first_line, language_id};

fn extension(ids: &mut LanguageIds, id: &str, ext: &str) {
    ids.register(id, Association::Extension(ext.into()));
}

fn file_name(ids: &mut LanguageIds, id: &str, name: &str) {
    ids.register(id, Association::FileName(name.into()));
}

fn pattern(ids: &mut LanguageIds, id: &str, glob: &str) {
    ids.register(id, Association::Pattern(glob.into()));
}

fn line(ids: &mut LanguageIds, id: &str, regex: &str) {
    ids.register(id, Association::FirstLine(first_line(regex).unwrap()));
}

#[test]
fn dynamically_register_text_mime() {
    let mut ids = LanguageIds::default();
    assert_eq!(ids.guess("foo.monaco", None), "unknown");

    extension(&mut ids, "monaco", ".monaco");
    assert_eq!(ids.guess("foo.monaco", None), "monaco");
    assert_eq!(ids.guess(".monaco", None), "monaco");

    file_name(&mut ids, "codefile", "Codefile");
    assert_eq!(ids.guess("Codefile", None), "codefile");
    assert_eq!(ids.guess("foo.Codefile", None), "unknown");

    pattern(&mut ids, "docker", "Docker*");
    assert_eq!(ids.guess("Docker-debug", None), "docker");
    assert_eq!(ids.guess("docker-PROD", None), "docker");

    line(&mut ids, "niceregex", "RegexesAreNice");
    let other = "Randomfile.noregistration";
    assert_eq!(ids.guess(other, Some("RegexesAreNice")), "niceregex");
    assert_eq!(ids.guess(other, Some("RegexesAreNotNice")), "unknown");
    assert_eq!(ids.guess("Codefile", Some("RegexesAreNice")), "codefile");
}

#[test]
fn mimes_priority() {
    let mut ids = LanguageIds::default();
    extension(&mut ids, "monaco", ".monaco");
    line(&mut ids, "foobar", "foobar");
    assert_eq!(ids.guess("foo.monaco", None), "monaco");
    assert_eq!(ids.guess("foo.monaco", Some("foobar")), "monaco");

    file_name(&mut ids, "winner", "dockerfile");
    pattern(&mut ids, "looser", "dockerfile*");
    assert_eq!(ids.guess("dockerfile", None), "winner");

    line(&mut ids, "azure-looser", "azure");
    line(&mut ids, "azure-winner", "azure");
    assert_eq!(ids.guess("azure", Some("azure")), "azure-winner");
}

#[test]
fn specificity_priority() {
    let mut ids = LanguageIds::default();
    extension(&mut ids, "monaco2", ".monaco2");
    file_name(&mut ids, "specific-monaco2", "specific.monaco2");
    assert_eq!(ids.guess("specific.monaco2", None), "specific-monaco2");
    assert_eq!(ids.guess("foo.monaco2", None), "monaco2");

    file_name(&mut ids, "specific-monaco3", "specific.monaco3");
    extension(&mut ids, "monaco3", ".monaco3");
    assert_eq!(ids.guess("specific.monaco3", None), "specific-monaco3");
    assert_eq!(ids.guess("foo.monaco3", None), "monaco3");
}

#[test]
fn longest_extension_wins() {
    let mut ids = LanguageIds::default();
    extension(&mut ids, "monaco", ".monaco");
    extension(&mut ids, "monaco-xml", ".monaco.xml");
    extension(&mut ids, "monaco-xml-build", ".monaco.xml.build");
    assert_eq!(ids.guess("foo.monaco", None), "monaco");
    assert_eq!(ids.guess("foo.monaco.xml", None), "monaco-xml");
    assert_eq!(ids.guess("foo.monaco.xml.build", None), "monaco-xml-build");
}

#[test]
fn pattern_matches_on_path_if_specified() {
    let mut ids = LanguageIds::default();
    pattern(&mut ids, "monaco", "**/dot.monaco.xml");
    pattern(&mut ids, "other", "*ot.other.xml");
    assert_eq!(ids.guess("/some/path/dot.monaco.xml", None), "monaco");
}

#[test]
fn last_registered_wins() {
    let mut ids = LanguageIds::default();
    pattern(&mut ids, "monaco", "**/dot.monaco.xml");
    pattern(&mut ids, "other", "**/dot.monaco.xml");
    assert_eq!(ids.guess("/some/path/dot.monaco.xml", None), "other");
}

#[test]
fn shebang_detection_for_typescript_runtimes() {
    let mut ids = LanguageIds::default();
    line(&mut ids, "typescript", r"^#!.*\b(deno|bun|ts-node)\b");
    for shebang in [
        "#!/usr/bin/env deno",
        "#!/usr/bin/env -S deno -A",
        "#!/usr/bin/deno",
        "#!/usr/bin/env bun",
        "#!/usr/bin/env -S bun run",
        "#!/usr/bin/env ts-node",
        "#!/usr/bin/env -S ts-node --esm",
    ] {
        assert_eq!(
            ids.guess("script", Some(shebang)),
            "typescript",
            "{shebang}"
        );
    }
    for shebang in [
        "#!/usr/bin/env node",
        "#!/usr/bin/env python",
        "#!/bin/bash",
    ] {
        assert_eq!(ids.guess("script", Some(shebang)), "unknown", "{shebang}");
    }
}

#[test]
fn vs_codes_own_languages() {
    for (path, id) in [
        (r"D:\dev\xscode\crates\ui\src\lib.rs", "rust"),
        ("src/main.ts", "typescript"),
        ("index.d.ts", "typescript"),
        ("App.tsx", "typescriptreact"),
        ("index.js", "javascript"),
        ("App.jsx", "javascriptreact"),
        ("package.json", "json"),
        ("tsconfig.json", "jsonc"),
        ("tsconfig.base.json", "jsonc"),
        (".vscode/settings.json", "jsonc"),
        ("README.md", "markdown"),
        // TOML comes with an extension, not with VS Code.
        ("Cargo.toml", "unknown"),
        ("notes.txt", "plaintext"),
        ("Dockerfile", "dockerfile"),
        ("docker-compose.yml", "dockercompose"),
        (".gitignore", "ignore"),
        ("/repo/.git/config", "properties"),
        ("build.ps1", "powershell"),
        ("Makefile", "makefile"),
        ("Cargo.lock", "unknown"),
    ] {
        assert_eq!(language_id(path, None), id, "{path}");
    }
}

#[test]
fn first_lines_of_vs_codes_own_languages() {
    assert_eq!(
        language_id("run", Some("#!/usr/bin/env node")),
        "javascript"
    );
    assert_eq!(language_id("run", Some("#!/bin/bash")), "shellscript");
    assert_eq!(
        language_id("run", Some("\u{feff}#!/usr/bin/python3")),
        "python"
    );
    assert_eq!(language_id("drawing", Some("<svg width=\"1\">")), "xml");
    assert_eq!(language_id("main.rs", Some("#!/bin/bash")), "rust");
    assert_eq!(language_id("run", Some("hello")), "unknown");
}
