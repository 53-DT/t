//! NetFiles Native: Rust/SDL2/OpenGL ES 2.0 rewrite of the NetFiles network file manager
//! for LG webOS 4.x televisions.
//!
//! STAGE 1 STATUS: this binary is only the platform probe. It has no user interface yet.
//! The UI, protocols and media pipeline arrive in later stages (HANDOFF/NEXT_STEPS.md).

mod dl;
mod elf;
mod probe;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn print_help() {
    println!("netfiles-native {}", VERSION);
    println!("Stage 1: platform probe only (no UI yet).");
    println!();
    println!("USAGE: netfiles-native [--probe] [--version] [--help]");
    println!("  --probe     print the platform report and write it to a file (default)");
    println!("  --version   print the version");
    println!();
    println!("The report is written to $NETFILES_PROBE_OUT, else /media/developer/netfiles-probe.txt,");
    println!("else /tmp/netfiles-probe.txt, else ./netfiles-probe.txt (first one that works).");
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("netfiles-native {}", VERSION);
        return;
    }
    if args.iter().any(|a| a == "--help" || a == "-h") {
        print_help();
        return;
    }

    let report = probe::build_report();
    print!("{}", report);
    match probe::write_report(&report) {
        Ok(path) => println!("\nReport written to {}", path.display()),
        Err(e) => eprintln!("\nCould not write the report file: {}", e),
    }
}
