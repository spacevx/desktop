mod client;
mod request;

use std::{
    io::{self, Write},
    process::ExitCode,
};

fn main() -> ExitCode {
    match client::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            let _unwritable = writeln!(io::stderr().lock(), "ERROR: {error:#}");
            ExitCode::FAILURE
        }
    }
}
