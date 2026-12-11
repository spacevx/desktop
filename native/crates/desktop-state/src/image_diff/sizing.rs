#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ImageSize {
    pub width: f32,
    pub height: f32,
}

impl ImageSize {
    pub const ZERO: Self = Self::new(0.0, 0.0);

    pub const fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }

    #[must_use]
    pub fn shrunk_by(self, amount: f32) -> Self {
        Self::new(
            (self.width - amount).max(0.0),
            (self.height - amount).max(0.0),
        )
    }

    pub fn is_empty(self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }
}

fn shrink_ratio(image: f32, container: f32) -> f32 {
    if container < image {
        image / container
    } else {
        1.0
    }
}

pub fn aspect_fit_size(image: ImageSize, container: ImageSize) -> ImageSize {
    let height_ratio = shrink_ratio(image.height, container.height);
    let width_ratio = shrink_ratio(image.width, container.width);
    let ratio = if width_ratio < height_ratio {
        height_ratio.max(1.0)
    } else {
        width_ratio.max(1.0)
    };
    ImageSize::new(image.width / ratio, image.height / ratio)
}

pub fn max_fit_size(previous: ImageSize, current: ImageSize, container: ImageSize) -> ImageSize {
    let previous = aspect_fit_size(previous, container);
    let current = aspect_fit_size(current, container);
    ImageSize::new(
        previous.width.max(current.width),
        previous.height.max(current.height),
    )
}

#[cfg(test)]
mod tests {
    use super::{ImageSize, aspect_fit_size, max_fit_size};

    #[test]
    fn keeps_an_image_that_fits_at_its_natural_size() {
        let fitted = aspect_fit_size(ImageSize::new(100.0, 50.0), ImageSize::new(400.0, 300.0));
        assert_eq!(fitted, ImageSize::new(100.0, 50.0));
    }

    #[test]
    fn shrinks_by_the_most_constrained_side() {
        let wide = aspect_fit_size(ImageSize::new(800.0, 200.0), ImageSize::new(400.0, 300.0));
        assert_eq!(wide, ImageSize::new(400.0, 100.0));
        let tall = aspect_fit_size(ImageSize::new(200.0, 600.0), ImageSize::new(400.0, 300.0));
        assert_eq!(tall, ImageSize::new(100.0, 300.0));
    }

    #[test]
    fn takes_the_largest_side_of_both_fitted_images() {
        let size = max_fit_size(
            ImageSize::new(120.0, 80.0),
            ImageSize::new(60.0, 160.0),
            ImageSize::new(400.0, 100.0),
        );
        assert_eq!(size, ImageSize::new(120.0, 100.0));
    }

    #[test]
    fn shrinks_without_going_negative() {
        assert_eq!(
            ImageSize::new(1.0, 10.0).shrunk_by(2.0),
            ImageSize::new(0.0, 8.0)
        );
        assert!(ImageSize::ZERO.is_empty());
    }
}
