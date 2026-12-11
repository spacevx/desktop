use crate::GitError;

const RECORD_SEPARATOR: &str = "\n";

#[derive(Clone, Copy, Debug)]
pub struct LogFormat<const N: usize> {
    fields: [&'static str; N],
}

impl<const N: usize> LogFormat<N> {
    pub const fn new(fields: [&'static str; N]) -> Self {
        Self { fields }
    }

    pub fn arguments(&self) -> [String; 2] {
        [
            "-z".to_owned(),
            format!("--format={}", self.fields.join("%x00")),
        ]
    }

    pub fn parse<'a>(&self, output: &'a str) -> Vec<[&'a str; N]> {
        let mut pieces: Vec<&str> = output.split('\0').collect();
        pieces.pop();
        pieces.as_chunks::<N>().0.to_vec()
    }

    pub fn parse_bytes<'a>(&self, output: &'a [u8]) -> Vec<[&'a [u8]; N]> {
        let mut pieces: Vec<&[u8]> = output.split(|byte| *byte == 0).collect();
        pieces.pop();
        pieces.as_chunks::<N>().0.to_vec()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ForEachRefFormat<const N: usize> {
    fields: [&'static str; N],
}

impl<const N: usize> ForEachRefFormat<N> {
    pub const fn new(fields: [&'static str; N]) -> Self {
        Self { fields }
    }

    pub fn argument(&self) -> String {
        format!("--format=%00{}%00", self.fields.join("%00"))
    }

    pub fn parse<'a>(
        &self,
        name: &'static str,
        output: &'a str,
    ) -> Result<Vec<[&'a str; N]>, GitError> {
        let mut pieces: Vec<&str> = output.split('\0').skip(1).collect();
        pieces.pop();
        let mut entries = Vec::new();
        for record in pieces.chunks(N + 1) {
            let (fields, separator) = record.split_at_checked(N).unwrap_or((record, &[]));
            if separator
                .first()
                .is_some_and(|text| *text != RECORD_SEPARATOR)
            {
                return Err(GitError::unexpected(
                    name,
                    "expected a newline between refs",
                ));
            }
            if let Ok(entry) = <[&str; N]>::try_from(fields) {
                entries.push(entry);
            }
        }
        Ok(entries)
    }
}

#[cfg(test)]
mod tests {
    use super::{ForEachRefFormat, LogFormat};

    #[test]
    fn builds_and_parses_a_log_format() {
        let format = LogFormat::new(["%H", "%s"]);
        assert_eq!(format.arguments(), ["-z", "--format=%H%x00%s"]);
        assert_eq!(
            format.parse("a1\0first\0b2\0second\0"),
            [["a1", "first"], ["b2", "second"]]
        );
        assert_eq!(
            format.parse_bytes(b"a1\0first\0"),
            [[b"a1".as_slice(), b"first"]]
        );
        assert_eq!(format.parse("").len(), 0);
    }

    #[test]
    fn builds_and_parses_a_for_each_ref_format() {
        let format = ForEachRefFormat::new(["%(refname)", "%(objectname)"]);
        assert_eq!(
            format.argument(),
            "--format=%00%(refname)%00%(objectname)%00"
        );
        let output = "\0refs/heads/main\0a1\0\n\0refs/heads/topic\0b2\0\n";
        assert_eq!(
            format.parse("test", output).unwrap(),
            [["refs/heads/main", "a1"], ["refs/heads/topic", "b2"]]
        );
        assert_eq!(format.parse("test", "").unwrap().len(), 0);
        assert!(format.parse("test", "\0a\0b\0x\0c\0d\0\n").is_err());
    }
}
