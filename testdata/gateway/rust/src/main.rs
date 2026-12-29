mod fabric;
mod session;
use std::io::{self, BufRead};

fn run(line: &str) -> Option<String> {
    let mut fields = line.split_whitespace();
    let reserve = fields.next()?;
    let live = fabric::Fabric::load(fields.next()?, reserve)?;
    let mut session = session::Session {
        live,
        snapshot: None,
    };
    Some(fields.map(|op| session.handle(op).unwrap_or('E')).collect())
}

fn main() -> io::Result<()> {
    for row in io::stdin().lock().lines() {
        println!("{}", run(&row?).ok_or(io::ErrorKind::InvalidData)?);
    }
    Ok(())
}
