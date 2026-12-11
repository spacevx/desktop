use std::mem;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Declaration {
    pub(crate) name: String,
    pub(crate) value: String,
}

pub(crate) fn custom_properties(stylesheet: &str, selector: &str) -> Vec<Declaration> {
    let stylesheet = without_comments(stylesheet);
    rule_bodies(&stylesheet, selector)
        .iter()
        .flat_map(|body| declarations(body))
        .filter(|declaration| declaration.name.starts_with("--"))
        .collect()
}

fn without_comments(stylesheet: &str) -> String {
    let mut output = String::with_capacity(stylesheet.len());
    let mut rest = stylesheet;
    while let Some((before, after)) = rest.split_once("/*") {
        output.push_str(before);
        rest = after.split_once("*/").map_or("", |(_, tail)| tail);
    }
    output.push_str(rest);
    output
}

fn rule_bodies(stylesheet: &str, selector: &str) -> Vec<String> {
    let mut bodies = Vec::new();
    let mut prelude = String::new();
    let mut body = String::new();
    let mut depth = 0_usize;
    for character in stylesheet.chars() {
        match (character, depth) {
            ('{', 0) => depth = 1,
            (';', 0) => prelude.clear(),
            (_, 0) => prelude.push(character),
            ('}', 1) => {
                if prelude.trim() == selector {
                    bodies.push(mem::take(&mut body));
                }
                body.clear();
                prelude.clear();
                depth = 0;
            }
            ('{', _) => {
                depth += 1;
                body.push(character);
            }
            ('}', _) => {
                depth = depth.saturating_sub(1);
                body.push(character);
            }
            _ => body.push(character),
        }
    }
    bodies
}

fn declarations(body: &str) -> Vec<Declaration> {
    let mut found = Vec::new();
    let mut current = String::new();
    let mut parentheses = 0_usize;
    let mut braces = 0_usize;
    for character in body.chars() {
        match character {
            '{' => {
                braces += 1;
                current.clear();
            }
            '}' => {
                braces = braces.saturating_sub(1);
                current.clear();
            }
            _ if braces > 0 => {}
            ';' if parentheses == 0 => {
                found.extend(declaration(&current));
                current.clear();
            }
            '(' => {
                parentheses += 1;
                current.push(character);
            }
            ')' => {
                parentheses = parentheses.saturating_sub(1);
                current.push(character);
            }
            _ => current.push(character),
        }
    }
    found.extend(declaration(&current));
    found
}

fn declaration(text: &str) -> Option<Declaration> {
    let (name, value) = text.split_once(':')?;
    Some(Declaration {
        name: name.trim().to_owned(),
        value: value.split_whitespace().collect::<Vec<_>>().join(" "),
    })
}

#[cfg(test)]
mod tests {
    use super::{Declaration, custom_properties};

    fn declaration(name: &str, value: &str) -> Declaration {
        Declaration {
            name: name.to_owned(),
            value: value.to_owned(),
        }
    }

    #[test]
    fn extracts_custom_properties_of_the_selector_only() {
        let stylesheet = "
            @charset \"UTF-8\";
            :root {
              /* ignored; even with a semicolon */
              --color: #fff;
              --shadow: 0 1px
                rgba(0, 0, 0, 0.5);
              color: red;
            }
            body.theme-dark { --color: #000; }
        ";
        assert_eq!(
            custom_properties(stylesheet, ":root"),
            vec![
                declaration("--color", "#fff"),
                declaration("--shadow", "0 1px rgba(0, 0, 0, 0.5)"),
            ]
        );
        assert_eq!(
            custom_properties(stylesheet, "body.theme-dark"),
            vec![declaration("--color", "#000")]
        );
    }

    #[test]
    fn skips_nested_rules() {
        let stylesheet = ":root { --a: 1px; .nested { --b: 2px; } --c: 3px; }";
        assert_eq!(
            custom_properties(stylesheet, ":root"),
            vec![declaration("--a", "1px"), declaration("--c", "3px")]
        );
    }
}
