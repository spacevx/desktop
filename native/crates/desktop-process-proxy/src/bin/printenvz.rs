use std::{
    io::{self, Write},
    process::ExitCode,
};

const BEGIN_MARKER: &[u8] = b"--printenvz--begin\n";
const END_MARKER: &[u8] = b"\n--printenvz--end\n";

fn print_environment() -> io::Result<()> {
    let mut output = io::stdout().lock();
    output.write_all(BEGIN_MARKER)?;
    for (key, value) in std::env::vars_os() {
        output.write_all(key.to_string_lossy().as_bytes())?;
        output.write_all(b"=")?;
        output.write_all(value.to_string_lossy().as_bytes())?;
        output.write_all(b"\0")?;
    }
    output.write_all(END_MARKER)?;
    output.flush()
}

fn main() -> ExitCode {
    match print_environment() {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}
