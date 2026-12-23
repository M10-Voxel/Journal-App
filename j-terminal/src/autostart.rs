//! J-TerminaL starts with the system, in the background (`--background`), like the Journal app's widgets. Written on
//! every start, so a moved program is found again:
//! - Windows: a value under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
//! - Linux: `~/.config/autostart/j-terminal.desktop` (XDG autostart, read by GNOME, KDE, Xfce and others).
//! - macOS: `~/Library/LaunchAgents/de.journal.jterminal.plist` (a launch agent run at sign-in).

pub const BACKGROUND: &str = "--background";
#[cfg(windows)]
const VALUE: &str = "J-TerminaL";

/// The command Windows runs at sign-in.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn command(exe: &std::path::Path) -> String { format!("\"{}\" {BACKGROUND}", exe.display()) }

/// The XDG autostart entry (Linux). Quoted as the Desktop Entry spec wants it.
#[cfg_attr(windows, allow(dead_code))]
pub fn desktop_entry(exe: &std::path::Path) -> String {
    let quoted = exe.display().to_string().replace('\\', "\\\\\\\\").replace('"', "\\\"").replace('`', "\\`").replace('$', "\\$");
    format!("[Desktop Entry]\nType=Application\nName=J-TerminaL\nComment=Journal per Tastatur\nExec=\"{quoted}\" {BACKGROUND}\nIcon=x-office-calendar\nTerminal=false\nNoDisplay=true\nX-GNOME-Autostart-enabled=true\n")
}

/// The launch agent (macOS).
#[cfg_attr(windows, allow(dead_code))]
pub fn launch_agent(exe: &std::path::Path) -> String {
    let escaped = exe.display().to_string().replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    format!(concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
        "<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n",
        "<plist version=\"1.0\">\n<dict>\n",
        "  <key>Label</key><string>{label}</string>\n",
        "  <key>ProgramArguments</key><array><string>{exe}</string><string>{background}</string></array>\n",
        "  <key>RunAtLoad</key><true/>\n",
        "  <key>ProcessType</key><string>Interactive</string>\n",
        "</dict>\n</plist>\n"), label = LAUNCH_AGENT, exe = escaped, background = BACKGROUND)
}

const LAUNCH_AGENT: &str = "de.journal.jterminal";

#[cfg(windows)]
pub fn register() -> Result<(), String> {
    use winreg::{enums::{HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE}, RegKey};
    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags("Software\\Microsoft\\Windows\\CurrentVersion\\Run", KEY_SET_VALUE | KEY_QUERY_VALUE)
        .map_err(|e| e.to_string())?;
    let wanted = command(&std::env::current_exe().map_err(|e| e.to_string())?);
    if key.get_value::<String, _>(VALUE).ok().as_deref() == Some(wanted.as_str()) { return Ok(()); }
    key.set_value(VALUE, &wanted).map_err(|e| e.to_string())
}

#[cfg(not(windows))]
pub fn register() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let home = std::env::var_os("HOME").filter(|home| !home.is_empty()).map(std::path::PathBuf::from).ok_or("HOME fehlt")?;
    let (file, wanted) = if cfg!(target_os = "macos") {
        (home.join("Library/LaunchAgents").join(format!("{LAUNCH_AGENT}.plist")), launch_agent(&exe))
    } else {
        let config = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()).map_or_else(|| home.join(".config"), std::path::PathBuf::from);
        (config.join("autostart").join("j-terminal.desktop"), desktop_entry(&exe))
    };
    write_if_changed(&file, &wanted)
}

#[cfg(not(windows))]
fn write_if_changed(file: &std::path::Path, wanted: &str) -> Result<(), String> {
    if std::fs::read_to_string(file).ok().as_deref() == Some(wanted) { return Ok(()); }
    if let Some(folder) = file.parent() { std::fs::create_dir_all(folder).map_err(|e| e.to_string())?; }
    std::fs::write(file, wanted).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_quoted_and_in_the_background() {
        let exe = std::path::Path::new(r"C:\Program Files\J-TerminaL\j-terminal.exe");
        assert_eq!(command(exe), r#""C:\Program Files\J-TerminaL\j-terminal.exe" --background"#);
    }

    #[test]
    fn linux_and_mac_start_it_in_the_background_too() {
        let entry = desktop_entry(std::path::Path::new("/home/test/Mein Ordner/j-terminal"));
        assert!(entry.starts_with("[Desktop Entry]\n"));
        assert!(entry.contains("\nExec=\"/home/test/Mein Ordner/j-terminal\" --background\n"));
        assert!(desktop_entry(std::path::Path::new("/opt/$x/j\"t")).contains(r#"Exec="/opt/\$x/j\"t" --background"#));
        let agent = launch_agent(std::path::Path::new("/Applications/J-TerminaL.app/Contents/MacOS/j-terminal"));
        assert!(agent.contains("<string>/Applications/J-TerminaL.app/Contents/MacOS/j-terminal</string><string>--background</string>"));
        assert!(agent.contains("<key>RunAtLoad</key><true/>"));
        assert!(launch_agent(std::path::Path::new("/a&b/j")).contains("/a&amp;b/j"));
    }
}
