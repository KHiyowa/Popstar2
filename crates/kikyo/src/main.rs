#![windows_subsystem = "windows"]

mod about;
#[allow(dead_code)]
mod diagnostic;
mod layout_help;
mod legacy_migration;
mod legacy_startup;
mod profile;
mod resident_instance;
mod settings;
mod shortcuts;
mod target_exclusion;
#[allow(dead_code)]
mod telemetry;
#[allow(dead_code)]
mod typing;
mod windows;
mod windows_exclusions;
mod windows_startup;
mod windows_tray;

fn main() -> std::process::ExitCode {
    let mut args = std::env::args_os().skip(1);
    let command = args.next();
    let resident = command.as_deref() == Some(std::ffi::OsStr::new("--resident-settings"));
    if !resident {
        // Reuse an existing terminal for command output and Ctrl+C.
        use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
        unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    }
    if command.as_deref() == Some(std::ffi::OsStr::new("--version")) {
        println!("Popstar {}", env!("CARGO_PKG_VERSION"));
        return std::process::ExitCode::SUCCESS;
    }
    if resident || command.as_deref() == Some(std::ffi::OsStr::new("--settings")) {
        if !resident && let Err(error) = legacy_startup::check() {
            return exit_status(Err(error.into()));
        }
        let result = args
            .next()
            .map(|p| Ok(p.into()))
            .unwrap_or_else(settings::default_path)
            .and_then(|path| settings::run(path, resident));
        if let Err(error) = &result {
            use windows_sys::{Win32::UI::WindowsAndMessaging::*, w};
            let message: Vec<_> =
                format!("設定画面を開けません。WebView2 Runtime と設定ファイルを確認してください。\n{error}\0")
                    .encode_utf16()
                    .collect();
            unsafe {
                MessageBoxW(
                    std::ptr::null_mut(),
                    message.as_ptr(),
                    w!("Popstar"),
                    MB_ICONERROR,
                );
            }
        }
        return exit_status(result);
    }
    if command.as_deref() == Some(std::ffi::OsStr::new("--login-startup")) {
        return exit_status(windows_startup::run(&args.collect::<Vec<_>>()));
    }
    if command.as_deref() == Some(std::ffi::OsStr::new("--show-effective")) {
        let result = match (args.next(), args.next()) {
            (path, None) => show_effective(path.as_deref().map(std::path::Path::new)),
            _ => Err("usage: popstar --show-effective [settings-file]".into()),
        };
        return exit_status(result);
    }
    if command.as_deref() == Some(std::ffi::OsStr::new("--migrate-legacy")) {
        let result = match (args.next(), args.next(), args.next()) {
            (Some(input), Some(output), None) => {
                legacy_migration::run(std::path::Path::new(&input), std::path::Path::new(&output))
            }
            _ => Err("usage: popstar --migrate-legacy <settings.json> <new-settings.ini>".into()),
        };
        return exit_status(result);
    }
    exit_status(windows::run())
}

fn show_effective(path: Option<&std::path::Path>) -> Result<(), Box<dyn std::error::Error>> {
    use std::io::Write;
    use windows::parse_selection;

    let path = match path {
        Some(path) => path.to_owned(),
        None => settings::default_path()?,
    };
    let text = std::fs::read_to_string(&path)?;
    let selection = parse_selection(&text)?;
    let report = if selection.has_layout() {
        selection.read(Some(&path))?.inspect()?
    } else {
        serde_json::json!({"unregistered": true})
    };
    let mut stdout = std::io::stdout().lock();
    serde_json::to_writer_pretty(&mut stdout, &report)?;
    writeln!(stdout)?;
    Ok(())
}

fn exit_status(result: Result<(), Box<dyn std::error::Error>>) -> std::process::ExitCode {
    match result {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Popstar: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}
