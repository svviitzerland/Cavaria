#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "shot") {
        cavaria::shot::main(&args[1..]);
        return;
    }
    if args.first().is_some_and(|a| a == "export-wiki") {
        cavaria::wiki::export(args.get(1).map_or("site", |s| s.as_str()));
        return;
    }
    let value = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned();
    let smoke = value("--smoke").and_then(|s| s.parse().ok());
    // Join a shared world: `--connect host:port [--name Ada]`.
    let connect = value("--connect").map(|addr| (addr, value("--name").unwrap_or_else(|| "Wanderer".into())));
    if let Err(e) = cavaria::app::run(smoke, connect) {
        eprintln!("Cavaria could not start: {e}");
        std::process::exit(1);
    }
}
