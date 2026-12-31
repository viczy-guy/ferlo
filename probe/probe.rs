// Temporary (#340): where a packaged app's writes land, its own and those of what it starts.
use std::{env, fs, io::Write, path::PathBuf, process::Command};

#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentPackageFullName(len: *mut u32, name: *mut u16) -> i32;
}

fn main() {
    let who = env::args().nth(1).unwrap_or_else(|| "app".into());
    let out = PathBuf::from(env::var_os("USERPROFILE").unwrap()).join(".ferlo-probe");
    let mut len = 0u32;
    let packaged = unsafe { GetCurrentPackageFullName(&mut len, std::ptr::null_mut()) } != 15700;
    let mut said = format!("{who}: packaged={packaged}");
    for (name, dir) in [
        ("local", PathBuf::from(env::var_os("LOCALAPPDATA").unwrap())),
        ("roaming", PathBuf::from(env::var_os("APPDATA").unwrap())),
        ("temp", env::temp_dir()),
    ] {
        let folder = dir.join(format!("FerloProbe-{who}"));
        let ok = fs::create_dir_all(&folder).and_then(|()| fs::write(folder.join("x.txt"), &who));
        said += &format!(" {name}={}", if ok.is_ok() { "written" } else { "refused" });
    }
    let mut log = fs::OpenOptions::new().create(true).append(true).open(out.join("log.txt")).unwrap();
    writeln!(log, "{said}").unwrap();
    drop(log);
    // A program from outside the package, as claude, gh and PowerShell are; then one it starts.
    let next = match who.as_str() {
        "app" => "child",
        "child" => "grandchild",
        _ => return,
    };
    let _ = Command::new(out.join("probe.exe")).arg(next).status();
    if who == "app" {
        let script = "New-Item -ItemType Directory -Force \"$env:LOCALAPPDATA\\FerloProbe-powershell\" | Out-Null; Set-Content \"$env:LOCALAPPDATA\\FerloProbe-powershell\\x.txt\" x";
        let _ = Command::new("powershell").args(["-NoProfile", "-Command", script]).status();
        fs::write(out.join("done.txt"), "done").unwrap();
    }
}
