//! Links `assets/novelist.res`, the compiled resource holding the exe's icon (id 1).

fn main() {
    println!("cargo:rerun-if-changed=assets/novelist.res");
    println!("cargo:rustc-link-arg-bins={}/assets/novelist.res", env!("CARGO_MANIFEST_DIR"));
}
