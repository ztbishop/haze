//! Small Windows-test build of the same command exposed by the editor as `haze go`.
fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    std::process::exit(katana_midi::go::run(&args));
}
