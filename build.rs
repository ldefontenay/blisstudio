//! Compiles the dialog templates, menus, manifest and version resource into
//! the exe. `embed-resource` runs rc.exe at build time; nothing of it ships.
fn main() {
    embed_resource::compile("blisstudio.rc", embed_resource::NONE)
        .manifest_required()
        .unwrap();
    println!("cargo:rerun-if-changed=blisstudio.rc");
    println!("cargo:rerun-if-changed=blisstudio.manifest");
}
