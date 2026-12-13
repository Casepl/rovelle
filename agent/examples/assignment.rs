use std::io::{self, Read};
use std::process::ExitCode;

fn main() -> io::Result<ExitCode> {
    let mut line = String::new();
    io::stdin().read_to_string(&mut line)?;
    match rovelle_agent::parse_assignment(&line, "demo/local") {
        Ok(id) => {
            println!("принято {id}");
            Ok(ExitCode::SUCCESS)
        }
        Err(error) => {
            eprintln!("отказ: {error}");
            Ok(ExitCode::FAILURE)
        }
    }
}
