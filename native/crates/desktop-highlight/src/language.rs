#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Dialect {
    Script,
    Css,
    Shell,
    Toml,
    Yaml,
    CMake,
    Generic,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Language {
    pub(crate) syntax: &'static str,
    pub(crate) dialect: Dialect,
}

struct Mapping {
    language: Language,
    keys: &'static [&'static str],
}

const fn mapping(syntax: &'static str, dialect: Dialect, keys: &'static [&'static str]) -> Mapping {
    Mapping {
        language: Language { syntax, dialect },
        keys,
    }
}

const XML_EXTENSIONS: &[&str] = &[
    ".xml", ".xaml", ".xsd", ".csproj", ".fsproj", ".vcxproj", ".vbproj", ".svg", ".resx",
    ".props", ".targets",
];
const CPP_EXTENSIONS: &[&str] = &[".cpp", ".hpp", ".cc", ".hh", ".hxx", ".cxx", ".ino"];

const EXTENSIONS: &[Mapping] = &[
    mapping("TypeScript", Dialect::Script, &[".ts", ".mts", ".cts"]),
    mapping("JavaScript", Dialect::Script, &[".js", ".mjs", ".cjs"]),
    mapping("JSON", Dialect::Script, &[".json"]),
    mapping("CoffeeScript", Dialect::Generic, &[".coffee"]),
    mapping(
        "TypeScriptReact",
        Dialect::Script,
        &[".tsx", ".mtsx", ".ctsx"],
    ),
    mapping("JavaScript", Dialect::Script, &[".jsx", ".mjsx", ".cjsx"]),
    mapping("HTML", Dialect::Generic, &[".html", ".htm", ".astro"]),
    mapping("HTML (ASP)", Dialect::Generic, &[".aspx", ".cshtml"]),
    mapping("Java Server Page (JSP)", Dialect::Generic, &[".jsp"]),
    mapping("CSS", Dialect::Css, &[".css"]),
    mapping("SCSS", Dialect::Css, &[".scss"]),
    mapping("Less", Dialect::Css, &[".less"]),
    mapping("Vue Component", Dialect::Generic, &[".vue"]),
    mapping("Svelte", Dialect::Generic, &[".svelte"]),
    mapping("Markdown", Dialect::Generic, &[".markdown", ".md", ".mdx"]),
    mapping("YAML", Dialect::Yaml, &[".yaml", ".yml"]),
    mapping("XML", Dialect::Generic, XML_EXTENSIONS),
    mapping("Diff", Dialect::Generic, &[".diff", ".patch"]),
    mapping("Objective-C", Dialect::Generic, &[".m"]),
    mapping("Scala", Dialect::Generic, &[".scala", ".sc"]),
    mapping("C#", Dialect::Generic, &[".cs", ".cake"]),
    mapping("Java", Dialect::Generic, &[".java"]),
    mapping("C", Dialect::Generic, &[".c", ".h"]),
    mapping("C++", Dialect::Generic, CPP_EXTENSIONS),
    mapping("Kotlin", Dialect::Generic, &[".kt"]),
    mapping("OCaml", Dialect::Generic, &[".ml"]),
    mapping("F#", Dialect::Generic, &[".fs", ".fsx", ".fsi"]),
    mapping("Swift", Dialect::Generic, &[".swift"]),
    mapping("Bourne Again Shell (bash)", Dialect::Shell, &[".sh"]),
    mapping("SQL", Dialect::Generic, &[".sql"]),
    mapping("Go", Dialect::Generic, &[".go"]),
    mapping("Perl", Dialect::Generic, &[".pl"]),
    mapping("PHP", Dialect::Generic, &[".php"]),
    mapping("Python", Dialect::Generic, &[".py", ".pyi", ".vpy"]),
    mapping("Ruby", Dialect::Generic, &[".rb"]),
    mapping(
        "Clojure",
        Dialect::Generic,
        &[".clj", ".cljc", ".cljs", ".edn"],
    ),
    mapping("Rust", Dialect::Generic, &[".rs"]),
    mapping("Elixir", Dialect::Generic, &[".ex", ".exs"]),
    mapping("R", Dialect::Generic, &[".r"]),
    mapping("Fortran (Fixed Form)", Dialect::Generic, &[".f"]),
    mapping("Fortran (Modern)", Dialect::Generic, &[".f90"]),
    mapping("Lua", Dialect::Generic, &[".lua", ".luau"]),
    mapping("Crystal", Dialect::Generic, &[".cr"]),
    mapping("Julia", Dialect::Generic, &[".jl"]),
    mapping("LaTeX", Dialect::Generic, &[".tex"]),
    mapping("Stylus", Dialect::Css, &[".styl"]),
    mapping("Ruby Slim", Dialect::Generic, &[".slim"]),
    mapping("Ruby Haml", Dialect::Generic, &[".haml"]),
    mapping("Lisp", Dialect::Generic, &[".ss", ".sls", ".scm"]),
    mapping("reStructuredText", Dialect::Generic, &[".rst"]),
    mapping("Puppet", Dialect::Generic, &[".pp"]),
    mapping("Protocol Buffer", Dialect::Generic, &[".proto"]),
    mapping("Java Properties", Dialect::Generic, &[".properties"]),
    mapping("Git Attributes", Dialect::Generic, &[".gitattributes"]),
    mapping("Git Ignore", Dialect::Generic, &[".gitignore"]),
    mapping("INI", Dialect::Generic, &[".editorconfig", ".ini"]),
    mapping("Pascal", Dialect::Generic, &[".pas"]),
    mapping("TOML", Dialect::Toml, &[".toml"]),
    mapping("Dart", Dialect::Generic, &[".dart"]),
    mapping("Zig", Dialect::Generic, &[".zig"]),
    mapping("CMake", Dialect::CMake, &[".cmake"]),
];

const FILE_NAMES: &[Mapping] = &[
    mapping("Dockerfile", Dialect::Generic, &["dockerfile"]),
    mapping("TOML", Dialect::Toml, &["cargo.lock"]),
];

const XML_DECLARATION: &str = "<?xml";
const SHEBANG: &str = "#!";
const INTERPRETERS: &[(&str, Language)] = &[
    ("ts-node", language("TypeScript", Dialect::Script)),
    ("node", language("JavaScript", Dialect::Script)),
    (
        "bash",
        language("Bourne Again Shell (bash)", Dialect::Shell),
    ),
    ("sh", language("Bourne Again Shell (bash)", Dialect::Shell)),
    ("python", language("Python", Dialect::Generic)),
];

const fn language(syntax: &'static str, dialect: Dialect) -> Language {
    Language { syntax, dialect }
}

fn find(mappings: &[Mapping], key: &str) -> Option<Language> {
    mappings
        .iter()
        .find(|mapping| mapping.keys.contains(&key))
        .map(|mapping| mapping.language)
}

fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

fn extension(name: &str) -> &str {
    match name.rfind('.') {
        Some(index) if index > 0 => name.get(index..).unwrap_or_default(),
        Some(_) | None => "",
    }
}

fn interpreter(first_line: &str) -> Option<Language> {
    let command = first_line.strip_prefix(SHEBANG)?;
    command.char_indices().find_map(|(index, _)| {
        let rest = command.get(index..)?;
        INTERPRETERS
            .iter()
            .find(|(name, _)| rest.starts_with(name))
            .map(|(_, language)| *language)
    })
}

fn guess(first_line: &str) -> Option<Language> {
    if first_line.starts_with(XML_DECLARATION) {
        return Some(language("XML", Dialect::Generic));
    }
    interpreter(first_line)
}

pub(crate) fn detect(path: &str, contents: &str) -> Option<Language> {
    let name = file_name(path);
    let first_line = contents.split('\n').next().unwrap_or_default();
    find(EXTENSIONS, &extension(name).to_lowercase())
        .or_else(|| find(FILE_NAMES, &name.to_lowercase()))
        .or_else(|| guess(first_line))
}

#[cfg(test)]
pub(crate) fn all_syntax_names() -> impl Iterator<Item = &'static str> {
    EXTENSIONS
        .iter()
        .chain(FILE_NAMES)
        .map(|mapping| mapping.language.syntax)
        .chain(INTERPRETERS.iter().map(|(_, language)| language.syntax))
}

#[cfg(test)]
mod tests {
    use super::{Dialect, detect, extension};

    fn syntax_of(path: &str, contents: &str) -> Option<&'static str> {
        detect(path, contents).map(|language| language.syntax)
    }

    #[test]
    fn follows_the_extension_table_of_the_typescript_highlighter() {
        assert_eq!(syntax_of("app/src/ui/app.tsx", ""), Some("TypeScriptReact"));
        assert_eq!(syntax_of("lib/index.MTS", ""), Some("TypeScript"));
        assert_eq!(syntax_of("styles/_diff.scss", ""), Some("SCSS"));
        assert_eq!(syntax_of("src\\main.rs", ""), Some("Rust"));
        assert_eq!(syntax_of("Project.csproj", ""), Some("XML"));
        assert_eq!(syntax_of("notes.txt", "plain"), None);
        assert_eq!(
            detect("style.css", "").map(|language| language.dialect),
            Some(Dialect::Css)
        );
    }

    #[test]
    fn matches_known_file_names_without_an_extension() {
        assert_eq!(syntax_of("docker/Dockerfile", ""), Some("Dockerfile"));
        assert_eq!(syntax_of("native/Cargo.lock", ""), Some("TOML"));
        assert_eq!(syntax_of(".gitignore", ""), None);
        assert_eq!(syntax_of("repo/.gitignore", ""), None);
    }

    #[test]
    fn reads_node_style_extensions() {
        assert_eq!(extension("a.ts"), ".ts");
        assert_eq!(extension(".gitignore"), "");
        assert_eq!(extension("archive.tar.gz"), ".gz");
        assert_eq!(extension("Makefile"), "");
    }

    #[test]
    fn guesses_the_language_from_the_first_line() {
        assert_eq!(
            syntax_of("run", "#!/bin/bash\necho"),
            Some("Bourne Again Shell (bash)")
        );
        assert_eq!(
            syntax_of("tool", "#!/usr/bin/env python3\n"),
            Some("Python")
        );
        assert_eq!(
            syntax_of("cli", "#!/usr/bin/env ts-node\n"),
            Some("TypeScript")
        );
        assert_eq!(
            syntax_of("cli", "#!/usr/bin/env node\n"),
            Some("JavaScript")
        );
        assert_eq!(syntax_of("cli", "#!/usr/bin/perl\n"), None);
        assert_eq!(
            syntax_of("data", "<?xml version=\"1.0\"?>\n<a/>"),
            Some("XML")
        );
        assert_eq!(syntax_of("data", "# heading"), None);
    }
}
