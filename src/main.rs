#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "shot") {
        cavaria::shot::main(&args[1..]);
        return;
    }
    let smoke = args.iter().position(|a| a == "--smoke").and_then(|i| args.get(i + 1)?.parse().ok());
    if let Err(e) = cavaria::app::run(smoke) {
        eprintln!("Cavaria could not start: {e}");
        std::process::exit(1);
    }
}
