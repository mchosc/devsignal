use std::{env, process::ExitCode};

fn main() -> ExitCode {
    if env::args_os().nth(1).is_some() {
        eprintln!("DevSignal commands are not available yet.");
        return ExitCode::from(2);
    }

    println!("DevSignal engine bootstrap");
    ExitCode::SUCCESS
}
