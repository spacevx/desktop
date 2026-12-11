use std::{
    fs,
    io::{self, Read, Write},
    path::Path,
};

use flate2::{Compression, read::GzDecoder, write::GzEncoder};

use crate::InstallError;

struct CountingReader<'a, R, F> {
    inner: R,
    consumed: u64,
    total: u64,
    on_progress: &'a mut F,
}

impl<R: Read, F: FnMut(f32)> Read for CountingReader<'_, R, F> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let count = self.inner.read(buffer)?;
        self.consumed = self
            .consumed
            .saturating_add(u64::try_from(count).unwrap_or(u64::MAX));
        (self.on_progress)(fraction(self.consumed, self.total));
        Ok(count)
    }
}

const PERMILLE: u16 = 1000;

fn fraction(consumed: u64, total: u64) -> f32 {
    if total == 0 {
        return 1.0;
    }
    let permille = consumed.min(total).saturating_mul(u64::from(PERMILLE)) / total;
    f32::from(u16::try_from(permille).unwrap_or(PERMILLE)) / f32::from(PERMILLE)
}

pub fn extract_payload(
    payload: &[u8],
    destination: &Path,
    mut on_progress: impl FnMut(f32),
) -> Result<(), InstallError> {
    if payload.is_empty() {
        return Err(InstallError::EmptyPayload);
    }
    fs::create_dir_all(destination).map_err(InstallError::io(format!(
        "cannot create {}",
        destination.display()
    )))?;
    let reader = CountingReader {
        inner: payload,
        consumed: 0,
        total: u64::try_from(payload.len()).unwrap_or(u64::MAX),
        on_progress: &mut on_progress,
    };
    let mut archive = tar::Archive::new(GzDecoder::new(reader));
    archive.set_overwrite(true);
    archive
        .unpack(destination)
        .map_err(InstallError::io(format!(
            "cannot extract the app into {}",
            destination.display()
        )))
}

pub fn write_payload(source: &Path, output: impl Write) -> io::Result<()> {
    let mut builder = tar::Builder::new(GzEncoder::new(output, Compression::best()));
    builder.follow_symlinks(true);
    builder.append_dir_all(".", source)?;
    builder.into_inner()?.finish()?.flush()
}
