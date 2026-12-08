use std::env;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.get(1).map(|s| s.as_str()) == Some("--version") {
        println!("minimal claude 1.0");
        return;
    }
    // Don't print markers
    std::process::exit(0);
}
