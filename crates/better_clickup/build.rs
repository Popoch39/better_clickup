//! Embeds the icon of the app in the Windows executable, which the Explorer, the taskbar and the
//! window take it from. Other platforms take it from their package: nothing to do there.

fn main() -> std::io::Result<()> {
    #[cfg(windows)]
    {
        const ICON: &str = "../../packaging/windows/app.ico";
        println!("cargo:rerun-if-changed={ICON}");
        winresource::WindowsResource::new()
            .set_icon(ICON)
            .compile()?;
    }
    Ok(())
}
