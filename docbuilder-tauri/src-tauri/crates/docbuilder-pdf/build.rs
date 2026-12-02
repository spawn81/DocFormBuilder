//! Segnala ai test se c'è il PDF di esempio (non è nel repository).
fn main() {
    println!("cargo::rustc-check-cfg=cfg(has_sample)");
    println!(
        "cargo::rerun-if-changed=tests/Modulo iscrizione concorso PNRR3 2025 - secondaria.pdf"
    );
    if std::path::Path::new("tests/Modulo iscrizione concorso PNRR3 2025 - secondaria.pdf").exists()
    {
        println!("cargo::rustc-cfg=has_sample");
    }
}
