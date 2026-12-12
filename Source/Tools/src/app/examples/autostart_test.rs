use std::os::windows::process::CommandExt;
use std::process::Command;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn main() {
    let exe = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.join("TgBotBridge.exe")))
        .unwrap_or_default();
    let exe = exe.to_string_lossy();
    let tr = format!("\"{exe}\" --autostart");
    let out = Command::new("schtasks.exe")
        .args([
            "/Create",
            "/TN",
            "TgBotBridgeRustTest",
            "/TR",
            &tr,
            "/SC",
            "ONLOGON",
            "/RL",
            "HIGHEST",
            "/DELAY",
            "0000:10",
            "/F",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .unwrap();
    println!("create status={}", out.status);
    let del = Command::new("schtasks.exe")
        .args(["/Delete", "/TN", "TgBotBridgeRustTest", "/F"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .unwrap();
    println!("delete status={}", del.status);
}
