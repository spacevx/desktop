use std::path::PathBuf;

pub(crate) const STDERR_FRAME: u8 = b'e';
pub(crate) const EXIT_FRAME: u8 = b'x';
pub(crate) const MAXIMUM_REQUEST_BYTES: usize = 16 * 1024 * 1024;
const MAXIMUM_LIST_LENGTH: usize = 16 * 1024;

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct HookRequest {
    pub(crate) token: String,
    pub(crate) arguments: Vec<String>,
    pub(crate) variables: Vec<(String, String)>,
    pub(crate) directory: PathBuf,
    pub(crate) stdin: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ParseOutcome {
    Incomplete,
    Invalid,
}

struct Reader<'a> {
    buffer: &'a [u8],
    position: usize,
}

impl<'a> Reader<'a> {
    fn field(&mut self) -> Result<&'a str, ParseOutcome> {
        let rest = self.buffer.get(self.position..).unwrap_or_default();
        let length = rest
            .iter()
            .position(|byte| *byte == 0)
            .ok_or(ParseOutcome::Incomplete)?;
        let field = rest.get(..length).ok_or(ParseOutcome::Invalid)?;
        self.position += length + 1;
        std::str::from_utf8(field).map_err(|_| ParseOutcome::Invalid)
    }

    fn count(&mut self) -> Result<usize, ParseOutcome> {
        let count = self
            .field()?
            .parse::<usize>()
            .map_err(|_| ParseOutcome::Invalid)?;
        if count > MAXIMUM_LIST_LENGTH {
            return Err(ParseOutcome::Invalid);
        }
        Ok(count)
    }

    fn bytes(&mut self, length: usize) -> Result<&'a [u8], ParseOutcome> {
        let end = self.position + length;
        let bytes = self
            .buffer
            .get(self.position..end)
            .ok_or(ParseOutcome::Incomplete)?;
        self.position = end;
        Ok(bytes)
    }
}

pub(crate) fn parse_request(buffer: &[u8]) -> Result<HookRequest, ParseOutcome> {
    let mut reader = Reader {
        buffer,
        position: 0,
    };
    let token = reader.field()?.to_owned();
    let argument_count = reader.count()?;
    let mut arguments = Vec::with_capacity(argument_count);
    for _ in 0..argument_count {
        arguments.push(reader.field()?.to_owned());
    }
    let variable_count = reader.count()?;
    let mut variables = Vec::with_capacity(variable_count);
    for _ in 0..variable_count {
        let entry = reader.field()?;
        if let Some((key, value)) = entry.split_once('=') {
            variables.push((key.to_owned(), value.to_owned()));
        }
    }
    let directory = PathBuf::from(reader.field()?);
    let stdin_length = reader
        .field()?
        .parse::<usize>()
        .map_err(|_| ParseOutcome::Invalid)?;
    if stdin_length > MAXIMUM_REQUEST_BYTES {
        return Err(ParseOutcome::Invalid);
    }
    let stdin = reader.bytes(stdin_length)?.to_vec();
    if arguments.is_empty() {
        return Err(ParseOutcome::Invalid);
    }
    Ok(HookRequest {
        token,
        arguments,
        variables,
        directory,
        stdin,
    })
}

pub(crate) fn stderr_frame(chunk: &[u8]) -> Option<Vec<u8>> {
    let length = u32::try_from(chunk.len()).ok()?;
    let mut frame = Vec::with_capacity(chunk.len() + 5);
    frame.push(STDERR_FRAME);
    frame.extend_from_slice(&length.to_le_bytes());
    frame.extend_from_slice(chunk);
    Some(frame)
}

pub(crate) fn exit_frame(code: i32) -> Vec<u8> {
    let mut frame = Vec::with_capacity(5);
    frame.push(EXIT_FRAME);
    frame.extend_from_slice(&code.to_le_bytes());
    frame
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{ParseOutcome, exit_frame, parse_request, stderr_frame};

    fn request(stdin: &[u8]) -> Vec<u8> {
        let mut bytes = b"token\x002\x00C:\\hooks\\pre-push.exe\x00origin\x002\x00GIT_DIR=.git\x00EMPTY=\x00C:\\work\x00".to_vec();
        bytes.extend_from_slice(stdin.len().to_string().as_bytes());
        bytes.push(0);
        bytes.extend_from_slice(stdin);
        bytes
    }

    #[test]
    fn parses_a_complete_request() {
        let parsed = parse_request(&request(b"refs\0with nul")).unwrap();
        assert_eq!(parsed.token, "token");
        assert_eq!(parsed.arguments, ["C:\\hooks\\pre-push.exe", "origin"]);
        assert_eq!(
            parsed.variables,
            [
                ("GIT_DIR".to_owned(), ".git".to_owned()),
                ("EMPTY".to_owned(), String::new())
            ]
        );
        assert_eq!(parsed.directory, Path::new("C:\\work"));
        assert_eq!(parsed.stdin, b"refs\0with nul");
    }

    #[test]
    fn waits_for_the_rest_of_a_partial_request() {
        let bytes = request(b"twelve bytes");
        for end in 0..bytes.len() {
            assert_eq!(
                parse_request(&bytes[..end]).err(),
                Some(ParseOutcome::Incomplete)
            );
        }
    }

    #[test]
    fn rejects_malformed_requests() {
        assert_eq!(
            parse_request(b"token\0many\0").err(),
            Some(ParseOutcome::Invalid)
        );
        assert_eq!(
            parse_request(b"token\x000\x000\x00C:\\\x000\x00").err(),
            Some(ParseOutcome::Invalid)
        );
        assert_eq!(
            parse_request(b"token\x0099999999\x00").err(),
            Some(ParseOutcome::Invalid)
        );
    }

    #[test]
    fn encodes_frames() {
        assert_eq!(stderr_frame(b"hi").unwrap(), b"e\x02\x00\x00\x00hi");
        assert_eq!(exit_frame(-1), b"x\xff\xff\xff\xff");
    }
}
