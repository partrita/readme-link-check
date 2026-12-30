fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::exit(readme_link_check::cli::run(&args));
}
