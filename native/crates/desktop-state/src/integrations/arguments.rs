pub const TARGET_PATH_ARGUMENT: &str = "%TARGET_PATH%";

const QUOTE: char = '"';
const BACKSLASH: char = '\\';

const fn is_blank(character: char) -> bool {
    matches!(character, ' ' | '\t')
}

struct Splitter {
    arguments: Vec<String>,
    current: String,
    backslashes: usize,
    quotes: usize,
}

impl Splitter {
    fn remove_backslashes(&mut self, count: usize) {
        let kept = self.current.len().saturating_sub(count);
        self.current.truncate(kept);
    }

    fn quote(&mut self, characters: &mut std::iter::Peekable<std::str::Chars<'_>>) {
        if self.backslashes.is_multiple_of(2) {
            self.remove_backslashes(self.backslashes / 2);
            self.quotes += 1;
        } else {
            self.remove_backslashes(self.backslashes / 2 + 1);
            self.current.push(QUOTE);
        }
        self.backslashes = 0;
        while characters.next_if_eq(&QUOTE).is_some() {
            self.quotes += 1;
            if self.quotes == 3 {
                self.current.push(QUOTE);
                self.quotes = 0;
            }
        }
        if self.quotes == 2 {
            self.quotes = 0;
        }
    }

    fn close(&mut self, characters: &mut std::iter::Peekable<std::str::Chars<'_>>) {
        self.arguments.push(std::mem::take(&mut self.current));
        self.backslashes = 0;
        while characters
            .next_if(|character| is_blank(*character))
            .is_some()
        {}
    }

    fn split(mut self, rest: &str) -> Vec<String> {
        let mut characters = rest.chars().peekable();
        let mut is_open = characters.peek().is_some();
        while let Some(character) = characters.next() {
            match character {
                blank if is_blank(blank) && self.quotes == 0 => {
                    self.close(&mut characters);
                    is_open = characters.peek().is_some();
                }
                BACKSLASH => {
                    self.current.push(BACKSLASH);
                    self.backslashes += 1;
                }
                QUOTE => self.quote(&mut characters),
                other => {
                    self.current.push(other);
                    self.backslashes = 0;
                }
            }
        }
        if is_open {
            self.arguments.push(self.current);
        }
        self.arguments
    }
}

fn program_name(command_line: &str) -> (String, &str) {
    let mut characters = command_line.char_indices();
    match characters.next() {
        Some((_, QUOTE)) => {
            let body = command_line.get(1..).unwrap_or_default();
            match body.find(QUOTE) {
                Some(end) => (
                    body.get(..end).unwrap_or_default().to_owned(),
                    body.get(end + 1..).unwrap_or_default(),
                ),
                None => (body.to_owned(), ""),
            }
        }
        Some(_) => {
            let end = command_line.find(is_blank).unwrap_or(command_line.len());
            (
                command_line.get(..end).unwrap_or_default().to_owned(),
                command_line.get(end..).unwrap_or_default(),
            )
        }
        None => (String::new(), ""),
    }
}

pub fn parse_command_line_arguments(command_line: &str) -> Vec<String> {
    if command_line.is_empty() {
        return Vec::new();
    }
    let (program, rest) = program_name(command_line);
    let splitter = Splitter {
        arguments: vec![program],
        current: String::new(),
        backslashes: 0,
        quotes: 0,
    };
    splitter.split(rest.trim_start_matches(is_blank))
}

pub fn expand_target_path_argument(arguments: &[String], target: &str) -> Vec<String> {
    let single = format!("'{TARGET_PATH_ARGUMENT}'");
    let double = format!("\"{TARGET_PATH_ARGUMENT}\"");
    arguments
        .iter()
        .map(|argument| {
            if *argument == single || *argument == double {
                target.to_owned()
            } else {
                argument.replace(TARGET_PATH_ARGUMENT, target)
            }
        })
        .collect()
}

pub fn has_target_path_argument(arguments: &[String]) -> bool {
    arguments
        .iter()
        .any(|argument| argument.contains(TARGET_PATH_ARGUMENT))
}

#[cfg(test)]
mod tests {
    use super::{
        expand_target_path_argument, has_target_path_argument, parse_command_line_arguments,
    };

    fn parsed(command_line: &str) -> Vec<String> {
        parse_command_line_arguments(command_line)
    }

    #[test]
    fn splits_on_blanks_like_command_line_to_argv() {
        assert_eq!(parsed("%TARGET_PATH%"), ["%TARGET_PATH%"]);
        assert_eq!(
            parsed("-n  %TARGET_PATH%\t--wait"),
            ["-n", "%TARGET_PATH%", "--wait"]
        );
        assert_eq!(parsed(" %TARGET_PATH%"), ["", "%TARGET_PATH%"]);
        assert_eq!(parsed(""), Vec::<String>::new());
    }

    #[test]
    fn reads_the_first_argument_without_escapes() {
        assert_eq!(parsed(r#""C:\a b\"c d"#), [r"C:\a b\", "c", "d"]);
        assert_eq!(parsed(r"C:\x\\ y"), [r"C:\x\\", "y"]);
        assert_eq!(parsed(r#""unterminated"#), ["unterminated"]);
    }

    #[test]
    fn applies_the_backslash_and_quote_rules_after_the_first_argument() {
        assert_eq!(parsed(r#"a "b c" d"#), ["a", "b c", "d"]);
        assert_eq!(parsed(r#"a \"b"#), ["a", "\"b"]);
        assert_eq!(parsed(r#"a \\"b c""#), ["a", r"\b c"]);
        assert_eq!(parsed(r#"a \\\"b"#), ["a", r#"\"b"#]);
        assert_eq!(parsed(r"a b\\c"), ["a", r"b\\c"]);
        assert_eq!(parsed(r#"a "b""c" d"#), ["a", "b\"c d"]);
        assert_eq!(parsed(r#"a """b""" c"#), ["a", "\"b\"", "c"]);
        assert_eq!(parsed(r#"a "" b"#), ["a", "", "b"]);
    }

    #[test]
    fn keeps_quoted_placeholders_and_paths_together() {
        assert_eq!(
            parsed(r#"--goto "%TARGET_PATH%" --new-window"#),
            ["--goto", "%TARGET_PATH%", "--new-window"]
        );
    }

    #[test]
    fn replaces_the_placeholder_with_the_target_path() {
        let arguments = vec![
            "'%TARGET_PATH%'".to_owned(),
            "\"%TARGET_PATH%\"".to_owned(),
            "--path=%TARGET_PATH%".to_owned(),
            "'--x=%TARGET_PATH%'".to_owned(),
            "plain".to_owned(),
        ];
        assert_eq!(
            expand_target_path_argument(&arguments, r"C:\repo"),
            [
                r"C:\repo",
                r"C:\repo",
                r"--path=C:\repo",
                r"'--x=C:\repo'",
                "plain"
            ]
        );
    }

    #[test]
    fn detects_the_placeholder() {
        assert!(has_target_path_argument(&["--x=%TARGET_PATH%".to_owned()]));
        assert!(!has_target_path_argument(&["--x".to_owned()]));
    }
}
