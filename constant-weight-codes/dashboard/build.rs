// Laravel Rust convention: rebuild when migrations or embedded assets change.
fn main() {
    println!("cargo::rerun-if-changed=database/migrations");
    println!("cargo::rerun-if-changed=assets");
}
