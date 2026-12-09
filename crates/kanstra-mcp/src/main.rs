use kanstra_mcp::{resolve_data_dir, Server};
use std::io::{BufRead, Write};

fn main() {
    // stdout is reserved for JSON-RPC; panics go to stderr only.
    std::panic::set_hook(Box::new(|info| {
        eprintln!("kanstra-mcp panic: {info}");
    }));

    let args: Vec<String> = std::env::args().skip(1).collect();
    let data_dir = match resolve_data_dir(
        &args,
        std::env::var("KANSTRA_DATA_DIR").ok(),
        std::env::var("HOME").ok(),
    ) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("kanstra-mcp: {e}");
            std::process::exit(2);
        }
    };
    if let Err(e) = std::fs::create_dir_all(&data_dir) {
        eprintln!("kanstra-mcp: cannot create {}: {e}", data_dir.display());
        std::process::exit(2);
    }

    let server = Server::new(data_dir);
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        if let Some(resp) = server.handle_line(&line) {
            let mut out = stdout.lock();
            if writeln!(out, "{resp}").and_then(|_| out.flush()).is_err() {
                break;
            }
        }
    }
}
