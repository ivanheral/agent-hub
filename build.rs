fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "Agent Hub");
        res.set(
            "FileDescription",
            "Lanzador multiplataforma de agentes de IA en local",
        );
        if let Err(err) = res.compile() {
            println!("cargo:warning=No se pudo embeber el icono de Windows: {err}");
        }
    }
    println!("cargo:rerun-if-changed=assets/icon.ico");
}
