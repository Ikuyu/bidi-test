
use std::process::Command;

fn main() {
    // Locate the FriBidi installation using Homebrew.
    let output = Command::new("brew")
        .args(["--prefix", "fribidi"])
        .output()
        .expect("Homebrew could not be found");

    assert!(
        output.status.success(),
        "FriBidi could not be found via Homebrew"
    );

    // Convert the Homebrew output into a UTF-8 string.
    let prefix = String::from_utf8(output.stdout)
        .expect("Invalid UTF-8 in Homebrew output");

    let prefix = prefix.trim();

    // Add the FriBidi library directory to the linker search path.
    println!("cargo:rustc-link-search=native={}/lib", prefix);

    // Link against the FriBidi library.
    println!("cargo:rustc-link-lib=fribidi");

    // Re-run this build script whenever build.rs changes.
    println!("cargo:rerun-if-changed=build.rs");
}
