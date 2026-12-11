pub mod custom;
pub mod octicons;
pub mod window;

use gpui_kit::{SharedString, Styled, Svg, px, svg};

const ASSET_DIRECTORY: &str = "icons/";
const ASSET_EXTENSION: &str = ".svg";

#[derive(Clone, Copy, Debug)]
pub struct IconSymbol {
    name: &'static str,
    variants: &'static [IconVariant],
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct IconVariant {
    height: u16,
    width: u16,
    asset_path: &'static str,
    document: &'static str,
}

impl IconVariant {
    pub(crate) const fn new(
        height: u16,
        width: u16,
        asset_path: &'static str,
        document: &'static str,
    ) -> Self {
        Self {
            height,
            width,
            asset_path,
            document,
        }
    }
}

impl IconSymbol {
    pub(crate) const fn new(name: &'static str, variants: &'static [IconVariant]) -> Self {
        Self { name, variants }
    }

    fn variant_for(self, height: u16) -> Option<&'static IconVariant> {
        self.variants
            .iter()
            .rev()
            .find(|variant| variant.height <= height)
            .or_else(|| self.variants.first())
    }
}

pub fn icon(symbol: IconSymbol, height: u16) -> Svg {
    let Some(variant) = symbol.variant_for(height) else {
        return svg();
    };
    let scaled_height = f32::from(height);
    let scaled_width = scaled_height * f32::from(variant.width) / f32::from(variant.height);
    svg()
        .path(SharedString::new_static(variant.asset_path))
        .w(px(scaled_width))
        .h(px(scaled_height))
        .flex_none()
}

pub(crate) fn document(asset_path: &str) -> Option<&'static str> {
    let stem = asset_path
        .strip_prefix(ASSET_DIRECTORY)?
        .strip_suffix(ASSET_EXTENSION)?;
    let (name, height) = stem.rsplit_once('-')?;
    let height: u16 = height.parse().ok()?;
    [custom::ALL, octicons::ALL, window::ALL]
        .into_iter()
        .find_map(|table| variant_document(table, name, height))
}

fn variant_document(table: &'static [IconSymbol], name: &str, height: u16) -> Option<&'static str> {
    let index = table
        .binary_search_by(|symbol| symbol.name.cmp(name))
        .ok()?;
    table
        .get(index)?
        .variants
        .iter()
        .find(|variant| variant.height == height)
        .map(|variant| variant.document)
}

#[cfg(test)]
mod tests {
    use super::{IconSymbol, custom, document, octicons, window};

    fn assert_sorted_by_name(table: &[IconSymbol]) {
        assert!(table.is_sorted_by(|left, right| left.name < right.name));
    }

    #[test]
    fn tables_are_sorted_for_binary_search() {
        assert_sorted_by_name(custom::ALL);
        assert_sorted_by_name(octicons::ALL);
        assert_sorted_by_name(window::ALL);
    }

    #[test]
    fn every_variant_resolves_to_its_own_document() {
        for symbol in custom::ALL.iter().chain(octicons::ALL).chain(window::ALL) {
            for variant in symbol.variants {
                assert_eq!(document(variant.asset_path), Some(variant.document));
            }
        }
    }

    #[test]
    fn picks_the_largest_natural_height_that_fits() {
        let heights = |requested| {
            octicons::MARK_GITHUB
                .variant_for(requested)
                .map(|variant| variant.height)
        };
        assert_eq!(heights(16), Some(16));
        assert_eq!(heights(20), Some(16));
        assert_eq!(heights(24), Some(24));
        assert_eq!(heights(8), Some(16));
    }

    #[test]
    fn rejects_unknown_assets() {
        assert_eq!(document("icons/does-not-exist-16.svg"), None);
        assert_eq!(document("icons/mark-github-17.svg"), None);
        assert_eq!(document("images/mark-github-16.svg"), None);
    }
}
