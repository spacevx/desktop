use std::{
    collections::BTreeSet,
    time::{Duration, Instant},
};

use super::{HIGHLIGHTER, HighlightRequest, highlight};
use crate::{HighlightError, TokenClass, content_lines, language::all_syntax_names};

fn tokens_of(path: &str, source: &str, line: usize) -> Vec<(String, TokenClass)> {
    let lines = BTreeSet::from([line]);
    let request = HighlightRequest {
        path,
        contents: source,
        lines: &lines,
    };
    let tokens = highlight(&request).unwrap();
    let text = content_lines(source).nth(line).unwrap();
    tokens
        .get(&line)
        .into_iter()
        .flatten()
        .map(|span| (text.get(span.range.clone()).unwrap().to_owned(), span.class))
        .collect()
}

fn has(tokens: &[(String, TokenClass)], text: &str, class: TokenClass) -> bool {
    tokens
        .iter()
        .any(|(token, token_class)| token == text && *token_class == class)
}

#[test]
fn classifies_typescript() {
    let tokens = tokens_of("a.ts", "const name: string = \"world\" // greet\n", 0);
    assert!(has(&tokens, "const", TokenClass::Keyword));
    assert!(has(&tokens, "string", TokenClass::Variable));
    assert!(has(&tokens, "\"world\"", TokenClass::String));
    assert!(has(&tokens, "// greet", TokenClass::Comment));
    assert!(!tokens.iter().any(|(text, _)| text == "name"));
}

#[test]
fn leaves_template_expressions_out_of_the_string() {
    let tokens = tokens_of("a.ts", "const a = `x ${count} y`\n", 0);
    assert!(has(&tokens, "`x ${", TokenClass::AltString));
    assert!(has(&tokens, "} y`", TokenClass::AltString));
    assert!(!tokens.iter().any(|(text, _)| text.contains("count")));
}

#[test]
fn classifies_rust() {
    let tokens = tokens_of("a.rs", "pub fn main() { let x = 42; }\n", 0);
    assert!(has(&tokens, "pub", TokenClass::Keyword));
    assert!(has(&tokens, "fn", TokenClass::Keyword));
    assert!(has(&tokens, "main", TokenClass::Def));
    assert!(has(&tokens, "42", TokenClass::Number));
}

#[test]
fn classifies_python() {
    let tokens = tokens_of("a.py", "def run():\n    return len(\"a\") and True\n", 1);
    assert!(has(&tokens, "return", TokenClass::Keyword));
    assert!(has(&tokens, "len", TokenClass::Builtin));
    assert!(has(&tokens, "and", TokenClass::Keyword));
    assert!(has(&tokens, "True", TokenClass::Atom));
}

#[test]
fn classifies_stylesheets_with_the_css_mode_rules() {
    let tokens = tokens_of("a.css", ".diff { color: var(--x); }\n", 0);
    assert!(has(&tokens, ".diff", TokenClass::Qualifier));
    assert!(has(&tokens, "color", TokenClass::Atom));
    assert!(has(&tokens, "--x", TokenClass::AltVariable));
}

#[test]
fn classifies_json_keys_as_uncoloured_properties() {
    let tokens = tokens_of("a.json", "{ \"key\": \"value\", \"on\": true }\n", 0);
    assert!(has(&tokens, "\"key\"", TokenClass::Property));
    assert!(has(&tokens, "\"value\"", TokenClass::String));
    assert!(has(&tokens, "true", TokenClass::Atom));
}

#[test]
fn classifies_markup() {
    let html = tokens_of("a.html", "<div class=\"a\">hi</div>\n", 0);
    assert!(has(&html, "<div", TokenClass::Tag));
    assert!(has(&html, "class", TokenClass::Attribute));
    assert!(has(&html, "\"a\"", TokenClass::String));
    let markdown = "# Title\n\n> quote\n\nSee `code` and <http://example.com>\n";
    assert!(has(
        &tokens_of("a.md", markdown, 0),
        "# Title",
        TokenClass::Header
    ));
    assert!(has(
        &tokens_of("a.md", markdown, 2),
        "> quote",
        TokenClass::Quote
    ));
    let link = tokens_of("a.md", markdown, 4);
    assert!(has(&link, "`code`", TokenClass::Comment));
    assert!(has(&link, "http://example.com", TokenClass::Link));
}

#[test]
fn classifies_configuration_files() {
    let toml = "[package]\nname = \"x\"\n";
    assert!(has(
        &tokens_of("Cargo.toml", toml, 0),
        "package",
        TokenClass::AltVariable
    ));
    let key = tokens_of("Cargo.toml", toml, 1);
    assert!(has(&key, "name", TokenClass::Property));
    assert!(has(&key, "\"x\"", TokenClass::String));
    let yaml = tokens_of("ci.yml", "key: value\n", 0);
    assert_eq!(yaml, [("key".to_owned(), TokenClass::Atom)]);
    let shell = tokens_of("run.sh", "echo \"hi\" && cd ..\n", 0);
    assert!(has(&shell, "echo", TokenClass::Atom));
    assert!(has(&shell, "\"hi\"", TokenClass::String));
}

#[test]
fn every_mapped_syntax_exists_in_the_bundled_set() {
    for name in all_syntax_names() {
        assert!(
            HIGHLIGHTER.syntaxes.find_syntax_by_name(name).is_some(),
            "{name}"
        );
    }
}

#[test]
fn only_returns_the_requested_lines() {
    let source = "fn a() {}\nfn b() {}\nfn c() {}\n";
    let lines = BTreeSet::from([0, 2]);
    let request = HighlightRequest {
        path: "lib.rs",
        contents: source,
        lines: &lines,
    };
    let tokens = highlight(&request).unwrap();
    assert_eq!(tokens.keys().copied().collect::<Vec<_>>(), [0, 2]);
}

#[test]
fn keeps_the_state_of_the_lines_before_the_requested_ones() {
    let source = "/* first\nstill a comment */ let x = 1;\n";
    let tokens = tokens_of("a.js", source, 1);
    assert!(has(&tokens, "still a comment */", TokenClass::Comment));
    assert!(has(&tokens, "let", TokenClass::Keyword));
}

#[test]
fn strips_carriage_returns_from_the_lines() {
    let source = "let a = 'x';\r\nlet b = 'y';\r\n";
    let tokens = tokens_of("a.js", source, 1);
    assert!(has(&tokens, "'y'", TokenClass::String));
    assert!(tokens.iter().all(|(text, _)| !text.contains('\r')));
}

#[test]
fn returns_nothing_for_unknown_files_and_empty_requests() {
    let lines = BTreeSet::from([0]);
    let unknown = HighlightRequest {
        path: "notes.txt",
        contents: "let a = 1;",
        lines: &lines,
    };
    assert!(highlight(&unknown).unwrap().is_empty());
    let none = BTreeSet::new();
    let empty = HighlightRequest {
        path: "a.rs",
        contents: "fn main() {}",
        lines: &none,
    };
    assert!(highlight(&empty).unwrap().is_empty());
}

#[test]
fn gives_up_after_the_deadline() {
    let lines = BTreeSet::from([0]);
    let request = HighlightRequest {
        path: "a.rs",
        contents: "fn main() {}",
        lines: &lines,
    };
    let past = Instant::now().checked_sub(Duration::from_secs(1)).unwrap();
    let result = HIGHLIGHTER.highlight(&request, past);
    assert!(matches!(result, Err(HighlightError::TimedOut)));
}
