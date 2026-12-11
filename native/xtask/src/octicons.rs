use std::{
    fs,
    io::{self, Write},
};

use anyhow::{Context, Result, ensure};
use serde_json::Value;

use crate::{arguments, rust_file, workspace};

const GENERATED_FILE: &str = "crates/desktop-kit/src/icons/octicons.rs";

struct Icon {
    name: String,
    variants: Vec<Variant>,
}

struct Variant {
    height: u16,
    width: u16,
    paths: Vec<String>,
}

pub(crate) fn run(options: &[String]) -> Result<()> {
    let repository = workspace::repository_root()?;
    let package = arguments::path_option(options, "--octicons")
        .unwrap_or_else(|| repository.join("node_modules/@primer/octicons"));
    let data_file = package.join("build/data.json");
    let data = fs::read_to_string(&data_file).with_context(|| {
        format!(
            "cannot read {}; run `npm ci` or pass --octicons <directory>",
            data_file.display()
        )
    })?;
    let icons = icons(&serde_json::from_str(&data)?)?;

    let target = workspace::native_root()?.join(GENERATED_FILE);
    rust_file::write_formatted(&target, &module(&icons))?;
    writeln!(
        io::stdout().lock(),
        "{} octicons written to {GENERATED_FILE}",
        icons.len()
    )?;
    Ok(())
}

fn icons(data: &Value) -> Result<Vec<Icon>> {
    let entries = data.as_object().context("octicon data is not an object")?;
    let mut icons = entries
        .iter()
        .map(|(name, entry)| icon(name, entry))
        .collect::<Result<Vec<_>>>()?;
    icons.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(icons)
}

fn icon(name: &str, entry: &Value) -> Result<Icon> {
    ensure!(
        name.starts_with(|character: char| character.is_ascii_lowercase()),
        "octicon `{name}` cannot be turned into a Rust identifier"
    );
    let heights = entry
        .get("heights")
        .and_then(Value::as_object)
        .with_context(|| format!("octicon `{name}` has no heights"))?;
    let mut variants = heights
        .iter()
        .map(|(height, value)| variant(height, value))
        .collect::<Result<Vec<_>>>()
        .with_context(|| format!("octicon `{name}` is malformed"))?;
    ensure!(!variants.is_empty(), "octicon `{name}` has no variant");
    variants.sort_by_key(|variant| variant.height);
    Ok(Icon {
        name: name.to_owned(),
        variants,
    })
}

fn variant(height: &str, value: &Value) -> Result<Variant> {
    let width = value
        .get("width")
        .and_then(Value::as_u64)
        .context("missing width")?;
    let children = value
        .pointer("/ast/children")
        .and_then(Value::as_array)
        .context("missing path list")?;
    let paths = children
        .iter()
        .map(|child| {
            child
                .pointer("/attributes/d")
                .and_then(Value::as_str)
                .map(str::to_owned)
                .context("path without data")
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Variant {
        height: height.parse().context("height is not a number")?,
        width: u16::try_from(width)?,
        paths,
    })
}

fn module(icons: &[Icon]) -> String {
    let mut lines = vec!["use super::{IconSymbol, IconVariant};".to_owned()];
    lines.extend(icons.iter().map(constant));
    let names: Vec<String> = icons.iter().map(|icon| constant_name(&icon.name)).collect();
    lines.push(format!(
        "pub(crate) const ALL: &[IconSymbol] = &[{}];",
        names.join(", ")
    ));
    lines.join("\n")
}

fn constant(icon: &Icon) -> String {
    let variants: Vec<String> = icon
        .variants
        .iter()
        .map(|variant| {
            format!(
                "IconVariant::new({}, {}, \"icons/{}-{}.svg\", r#\"{}\"#)",
                variant.height,
                variant.width,
                icon.name,
                variant.height,
                document(variant)
            )
        })
        .collect();
    format!(
        "pub const {}: IconSymbol = IconSymbol::new(\"{}\", &[{}]);",
        constant_name(&icon.name),
        icon.name,
        variants.join(", ")
    )
}

fn constant_name(name: &str) -> String {
    name.replace('-', "_").to_ascii_uppercase()
}

fn document(variant: &Variant) -> String {
    let mut paths = String::new();
    for data in &variant.paths {
        paths.push_str("<path d=\"");
        paths.push_str(data);
        paths.push_str("\"/>");
    }
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {} {}\">{paths}</svg>",
        variant.width, variant.height
    )
}
