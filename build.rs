fn main() {
    for file in [
        "stillboat.rc",
        "assets/stillboat.ico",
        "assets/app.manifest",
        "THIRD-PARTY.txt",
    ] {
        println!("cargo:rerun-if-changed={file}");
    }
    embed_resource::compile("stillboat.rc", embed_resource::NONE)
        .manifest_required()
        .expect("The Windows SDK resource compiler is required");
}
