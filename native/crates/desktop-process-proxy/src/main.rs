mod client;

use std::{
    io::{self, Write},
    process::ExitCode,
};

fn main() -> ExitCode {
    match client::run() {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            let _unwritable = writeln!(io::stderr().lock(), "ERROR: {error:#}");
            ExitCode::FAILURE
        }
    }
}
