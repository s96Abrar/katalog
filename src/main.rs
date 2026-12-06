use clap::Parser;

fn main() {
    let args = katalog::Args::parse();
    if let Err(e) = katalog::run(&args) {
        eprintln!("error: {e:#}");
        std::process::exit(1);
    }
}
