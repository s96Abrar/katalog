use clap::Parser;
use katalog::ui;

fn main() {
    let args = katalog::Args::parse();
    if let Err(e) = katalog::run(&args) {
        report_error(&format!("{e:#}"));
        std::process::exit(1);
    }
}

/// `error:` red and `hint:` lines yellow on a colour terminal; plain otherwise.
fn report_error(text: &str) {
    let mut lines = text.lines();
    let first = lines.next().unwrap_or_default();
    eprintln!("{} {first}", ui::paint(ui::RED, "error:"));
    for line in lines {
        if line.starts_with("hint:") {
            eprintln!("{}", ui::paint(ui::YELLOW, line));
        } else {
            eprintln!("{line}");
        }
    }
}
