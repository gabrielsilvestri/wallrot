// Põe o ícone (ui/icone.ico) dentro do wallrot.exe.
fn main() {
    println!("cargo:rerun-if-changed=ui/icone.rc");
    println!("cargo:rerun-if-changed=ui/icone.ico");
    embed_resource::compile("ui/icone.rc", embed_resource::NONE)
        .manifest_optional()
        .unwrap();
}
