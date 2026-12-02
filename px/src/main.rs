use px::config::Config;
use px::repository;

fn main() {
    let args: Vec<String> = std::env::args().collect();

    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("px 0.1.0");
        return;
    }
    if args.iter().any(|a| a == "--help" || a == "-h") {
        print_help();
        return;
    }

    // Command dispatch (M3.3: sync only).
    if args.len() >= 2 && args[1] == "sync" {
        let cfg = Config::from_env();
        match repository::sync(&cfg.repo_url, std::path::Path::new(&cfg.repo_cache_db_path)) {
            Ok(res) => {
                println!(
                    "Synced {} packages (schema v{})",
                    res.packages, res.schema_version
                );
            }
            Err(e) => {
                eprintln!("error: {}", e);
                std::process::exit(e.exit_code());
            }
        }
        return;
    }

    if args.len() >= 2 {
        eprintln!("unknown command: {}", args[1]);
        eprintln!("Try 'px --help' for usage.");
        std::process::exit(2);
    }

    println!("px 0.1.0");
    println!("Try 'px --help' for usage.");
}

fn print_help() {
    println!("px 0.1.0 - package manager for opux");
    println!();
    println!("Usage: px <COMMAND> [OPTIONS]");
    println!();
    println!("Commands:");
    println!("  sync     Sync repository index");
    println!();
    println!("Options:");
    println!("  -h, --help     Print help");
    println!("  -V, --version  Print version");
}
