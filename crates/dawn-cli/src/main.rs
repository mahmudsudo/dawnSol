use std::env;

fn main() {
    let command = env::args().nth(1).unwrap_or_else(|| "info".to_owned());
    match command.as_str() {
        "info" => {
            let scenario = dawn_fixtures::smoke_scenario().expect("valid built-in fixture");
            println!("DAWN bounded-search research engine");
            println!("fixture: {}", scenario.id);
            println!("synthetic interval: [{}..={}] (width {})",
                scenario.interval.lower(), scenario.interval.upper(), scenario.interval.width());
            println!("synthetic target count: {}", scenario.target_count);
            println!("No production wallet-key search is performed.");
        }
        other => {
            eprintln!("unknown command: {other}\nusage: dawn [info]");
            std::process::exit(2);
        }
    }
}
