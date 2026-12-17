use std::process::Command;

fn main() {
    let status = Command::new("/bin/sh")
            .arg("-c")
            .arg("exec just blueprint-compile")
            .status()
            .expect("Failed to run bash for blueprint-compiler");

    assert!(
        status.success(),
        "blueprint-compiler batch-compile failed with status: {status}"
    );

    glib_build_tools::compile_resources(
        &["resources"],
        "resources/resources.gresource.xml",
        "mpv-gui.gresource",
    );
}
