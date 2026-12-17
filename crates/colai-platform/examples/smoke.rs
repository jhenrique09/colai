//! macOS only: the code is in [`macos/smoke.rs`](macos/smoke.rs), which documents how to run it.
//! Elsewhere (the Linux CI) this example builds to a stub.

#[cfg(target_os = "macos")]
#[path = "macos/smoke.rs"]
mod imp;

#[cfg(target_os = "macos")]
fn main() {
    imp::main()
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("this example needs macOS");
}
