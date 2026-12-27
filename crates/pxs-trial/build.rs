//! Which Engine this is, for whoever asks it: the commit of the web player it goes with (scripts/build-trial.sh says it).
fn main() {
    println!("cargo:rerun-if-env-changed=PXS_ENGINE");
    println!("cargo:rustc-env=PXS_ENGINE={}", std::env::var("PXS_ENGINE").unwrap_or_else(|_| "dev".into()));
}
