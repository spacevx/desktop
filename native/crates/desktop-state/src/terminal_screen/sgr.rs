use vte::Params;

use super::style::{TerminalAttribute, TerminalColor, TerminalStyle};

const FOREGROUND: u16 = 38;
const BACKGROUND: u16 = 48;
const INDEXED_MODE: u16 = 5;
const RGB_MODE: u16 = 2;

#[derive(Clone, Copy)]
enum Layer {
    Foreground,
    Background,
}

fn set(style: &mut TerminalStyle, layer: Layer, color: TerminalColor) {
    match layer {
        Layer::Foreground => style.foreground = color,
        Layer::Background => style.background = color,
    }
}

fn channel(value: u16) -> u8 {
    u8::try_from(value).unwrap_or(u8::MAX)
}

fn offset_index(code: u16, base: u16, offset: u8) -> TerminalColor {
    TerminalColor::Indexed(channel(code.saturating_sub(base)).saturating_add(offset))
}

fn color_from_subparameters(values: &[u16]) -> Option<TerminalColor> {
    match values {
        [INDEXED_MODE, index, ..] => Some(TerminalColor::Indexed(channel(*index))),
        [RGB_MODE, _, red, green, blue, ..] | [RGB_MODE, red, green, blue] => Some(
            TerminalColor::Rgb(channel(*red), channel(*green), channel(*blue)),
        ),
        _ => None,
    }
}

fn next_value<'a>(parameters: &mut impl Iterator<Item = &'a [u16]>) -> Option<u16> {
    parameters
        .next()
        .and_then(|parameter| parameter.first().copied())
}

fn color_from_parameters<'a>(
    parameters: &mut impl Iterator<Item = &'a [u16]>,
) -> Option<TerminalColor> {
    match next_value(parameters)? {
        INDEXED_MODE => next_value(parameters).map(|index| TerminalColor::Indexed(channel(index))),
        RGB_MODE => {
            let red = next_value(parameters)?;
            let green = next_value(parameters)?;
            let blue = next_value(parameters)?;
            Some(TerminalColor::Rgb(
                channel(red),
                channel(green),
                channel(blue),
            ))
        }
        _ => None,
    }
}

fn apply_code(style: &mut TerminalStyle, code: u16) {
    match code {
        0 => *style = TerminalStyle::default(),
        1 => style.attributes.insert(TerminalAttribute::Bold),
        2 => style.attributes.insert(TerminalAttribute::Dim),
        3 => style.attributes.insert(TerminalAttribute::Italic),
        4 | 21 => style.attributes.insert(TerminalAttribute::Underline),
        7 => style.attributes.insert(TerminalAttribute::Inverse),
        22 => {
            style.attributes.remove(TerminalAttribute::Bold);
            style.attributes.remove(TerminalAttribute::Dim);
        }
        23 => style.attributes.remove(TerminalAttribute::Italic),
        24 => style.attributes.remove(TerminalAttribute::Underline),
        27 => style.attributes.remove(TerminalAttribute::Inverse),
        30..=37 => style.foreground = offset_index(code, 30, 0),
        39 => style.foreground = TerminalColor::Default,
        40..=47 => style.background = offset_index(code, 40, 0),
        49 => style.background = TerminalColor::Default,
        90..=97 => style.foreground = offset_index(code, 90, 8),
        100..=107 => style.background = offset_index(code, 100, 8),
        _ => {}
    }
}

const fn layer_of(code: u16) -> Option<Layer> {
    match code {
        FOREGROUND => Some(Layer::Foreground),
        BACKGROUND => Some(Layer::Background),
        _ => None,
    }
}

pub(super) fn apply(style: &mut TerminalStyle, parameters: &Params) {
    if parameters.is_empty() {
        *style = TerminalStyle::default();
        return;
    }
    let mut iterator = parameters.iter();
    while let Some(parameter) = iterator.next() {
        let Some((code, subparameters)) = parameter.split_first() else {
            continue;
        };
        match (layer_of(*code), subparameters.is_empty()) {
            (Some(layer), true) => {
                if let Some(color) = color_from_parameters(&mut iterator) {
                    set(style, layer, color);
                }
            }
            (Some(layer), false) => {
                if let Some(color) = color_from_subparameters(subparameters) {
                    set(style, layer, color);
                }
            }
            (None, true) => apply_code(style, *code),
            (None, false) => apply_extended_code(style, *code, subparameters),
        }
    }
}

fn apply_extended_code(style: &mut TerminalStyle, code: u16, subparameters: &[u16]) {
    match (code, subparameters) {
        (4, [0, ..]) => style.attributes.remove(TerminalAttribute::Underline),
        _ => apply_code(style, code),
    }
}
