fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let mut resources = winresource::WindowsResource::new();
    // The DLL is loaded into other programs: complete publisher details, as
    // on muelle.exe, are what antivirus heuristics expect (issue #82), and
    // code signing checks that every signed file names the same product.
    resources.set("ProductName", "Dock4Win");
    resources.set("FileDescription", "Dock4Win Genie minimize hook");
    resources.set("Comments", "Powered by MacUniverse IT");
    resources.set("CompanyName", "MacUniverse IT");
    resources.set("LegalCopyright", "Copyright (c) 2026 MacUniverse IT");
    resources.set("OriginalFilename", "muelle_hook.dll");
    resources.set("InternalName", "muelle_hook");
    if let Err(error) = resources.compile() {
        println!("cargo:warning=no se pudieron incrustar los recursos: {error}");
    }
}
