use std::env;

fn usage() {
    eprintln!("usage:");
    eprintln!("  dawn info");
    eprintln!("  dawn bench [workers] [operations-per-worker]");
}

fn main() {
    let mut args = env::args().skip(1);
    let command = args.next().unwrap_or_else(|| "info".to_owned());

    match command.as_str() {
        "info" => {
            let scenario = dawn_fixtures::smoke_scenario().expect("valid built-in fixture");
            println!("DAWN bounded-interval research engine");
            println!(
                "fixture: {}",
                scenario.id
            );
            println!(
                "synthetic interval: [{}..={}] (width {})",
                scenario.interval.lower(),
                scenario.interval.upper(),
                scenario.interval.width()
            );
            println!("synthetic target count: {}", scenario.target_count);
            println!("No production wallet-key search is performed.");
        }
        "bench" => {
            let workers = parse_usize_arg(args.next(), 1, "workers");
            let operations = parse_u64_arg(args.next(), 100_000, "operations-per-worker");
            if args.next().is_some() {
                usage();
                std::process::exit(2);
            }

            let scenario = dawn_fixtures::smoke_scenario().expect("valid built-in fixture");
            match dawn_bench::run_synthetic_benchmark(
                scenario.id,
                scenario.target_count,
                workers,
                operations,
            ) {
                Ok(result) => {
                    println!("fixture: {}", result.record.fixture_id);
                    println!("workers: {}", result.record.worker_count);
                    println!("operations: {}", result.record.operations);
                    println!(
                        "elapsed_ms: {:.3}",
                        result.record.elapsed.as_secs_f64() * 1_000.0
                    );
                    println!(
                        "operations_per_second: {:.2}",
                        result.record.operations_per_second().unwrap_or(0.0)
                    );
                    println!("checksum: {:016x}", result.checksum);
                    println!("workload: synthetic integer arithmetic; not interval search");
                }
                Err(error) => {
                    eprintln!("benchmark configuration error: {error}");
                    std::process::exit(2);
                }
            }
        }
        _ => {
            usage();
            std::process::exit(2);
        }
    }
}

fn parse_usize_arg(value: Option<String>, default: usize, name: &str) -> usize {
    match value {
        None => default,
        Some(value) => match value.parse::<usize>() {
            Ok(parsed) => parsed,
            Err(_) => {
                eprintln!("invalid {name}: {value}");
                usage();
                std::process::exit(2);
            }
        },
    }
}

fn parse_u64_arg(value: Option<String>, default: u64, name: &str) -> u64 {
    match value {
        None => default,
        Some(value) => match value.parse::<u64>() {
            Ok(parsed) => parsed,
            Err(_) => {
                eprintln!("invalid {name}: {value}");
                usage();
                std::process::exit(2);
            }
        },
    }
}
