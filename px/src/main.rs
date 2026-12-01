fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("px 0.1.0");
        return;
    }
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("px 0.1.0 - package manager for opux");
        println!();
        println!("Usage: px <COMMAND> [OPTIONS]");
        println!();
        println!("Commands (MVP, planned):");
        println!("  sync     Sync repository index");
        println!("  search   Search packages");
        println!("  info     Show package info");
        println!("  install  Install package(s)");
        println!("  remove   Remove package(s)");
        println!("  upgrade  Upgrade package(s)");
        println!("  query    Query installed packages");
        println!();
        println!("Options:");
        println!("  -h, --help     Print help");
        println!("  -V, --version  Print version");
        return;
    }
    println!("px 0.1.0");
    println!("Try 'px --help' for usage.");
}
