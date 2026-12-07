//! Letting phones through Windows Firewall (PRD F-08).
//!
//! Windows asks once when Sendme first listens. If that prompt was missed or
//! the Wi-Fi is marked Public, phones can't connect. This adds an inbound
//! allow rule for this exe on private networks, through a UAC prompt the user
//! answers themselves.

use serde::Serialize;

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    Added,
    AlreadyAllowed,
}

#[cfg(windows)]
pub fn allow_sendme() -> Result<Outcome, String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let exe = std::env::current_exe().map_err(|err| format!("Couldn't find Sendme's program file ({err})."))?;
    let exe = exe.to_string_lossy().into_owned();
    if rule_allows(&exe) {
        return Ok(Outcome::AlreadyAllowed);
    }

    let netsh_args = format!(
        "advfirewall firewall add rule name=\"{RULE_NAME}\" dir=in action=allow program=\"{exe}\" enable=yes profile=private,domain"
    );
    let script = format!(
        "Start-Process -FilePath netsh -Verb RunAs -Wait -WindowStyle Hidden -ArgumentList '{}'",
        netsh_args.replace('\'', "''")
    );
    let status = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(|err| format!("Couldn't ask Windows for permission ({err})."))?;
    if !status.success() {
        return Err("Windows didn't make the change. When the permission prompt appears, choose Yes.".into());
    }
    if rule_allows(&exe) {
        Ok(Outcome::Added)
    } else {
        Err("The firewall rule wasn't added. Try again, and choose Yes on the permission prompt.".into())
    }
}

#[cfg(not(windows))]
pub fn allow_sendme() -> Result<Outcome, String> {
    Err("Firewall help is only for Windows.".into())
}

#[cfg(windows)]
const RULE_NAME: &str = "Sendme";

/// Whether a "Sendme" rule already allows this exact program.
#[cfg(windows)]
fn rule_allows(exe: &str) -> bool {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let Ok(output) = Command::new("netsh")
        .args(["advfirewall", "firewall", "show", "rule", &format!("name={RULE_NAME}"), "verbose"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    else {
        return false;
    };
    // Labels are translated on non-English Windows; the path is not.
    String::from_utf8_lossy(&output.stdout).to_lowercase().contains(&exe.to_lowercase())
}
