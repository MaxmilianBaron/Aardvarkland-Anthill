use std::{io, path::Path};
use std::os::windows::process::CommandExt;

use crate::release_paths::{install_root, MARKER, NOTES_FROM};
const SEEN: &str = "CHANGELOG-SEEN.txt";
const HISTORY: &str = include_str!("../CHANGELOG.md");

fn version(text: &str) -> Option<[u32;3]> {
    let mut parts = text.trim().trim_start_matches('v').split('.');
    let result = [parts.next()?.parse().ok()?,parts.next()?.parse().ok()?,parts.next()?.parse().ok()?];
    parts.next().is_none().then_some(result)
}

fn notes(history: &str, from: [u32;3], through: [u32;3]) -> String {
    let mut entries: Vec<_> = history.split("## ").filter_map(|section| {
        let (heading, body) = section.split_once('\n')?;
        let number=version(heading)?;
        (from < number && number <= through).then_some((number,heading.trim(),body.trim()))
    }).collect();
    entries.sort_by_key(|entry| entry.0);
    entries.into_iter().map(|(_,heading,body)| format!("{heading}\n{body}"))
        .collect::<Vec<_>>().join("\n\n")
}

pub fn show_pending() {
    let Ok(exe)=std::env::current_exe() else { return };
    let Some(release) = exe.parent() else { return };
    let install = install_root(release);
    let current=env!("CARGO_PKG_VERSION");
    let Some(through)=version(current) else { return };
    let read_version=|name| std::fs::read_to_string(install.join(name))
        .ok().and_then(|value| version(&value));
    let installed = crate::file_store::read(&release.join(MARKER), 64).ok()
        .and_then(|bytes| std::str::from_utf8(&bytes).ok().and_then(version));
    if installed != Some(through) || read_version(SEEN)==Some(through) { return; }
    let from=read_version(NOTES_FROM).or_else(||read_version("DESKTOP-VERSION.txt"));
    let Some(from)=from.filter(|old| *old < through) else { return };
    let message=notes(HISTORY,from,through);
    if !message.is_empty() && show(current,&message).is_ok() {
        if crate::file_store::write(&install.join(SEEN), current.as_bytes()).is_ok() {
            let _=std::fs::remove_file(install.join(NOTES_FROM));
        }
    }
}

fn show(current: &str, message: &str) -> io::Result<()> {
    let win=std::env::var_os("SystemRoot").ok_or_else(||io::Error::other("Missing Windows folder"))?;
    let powershell=Path::new(&win).join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let script=r#"
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms,System.Drawing
[Windows.Forms.Application]::EnableVisualStyles()
Add-Type -ReferencedAssemblies System.Windows.Forms -TypeDefinition @'
using System.Windows.Forms;

public sealed class DismissUpdateNotes : IMessageFilter {
    private readonly Form form;
    public DismissUpdateNotes(Form form) { this.form = form; }

    public bool PreFilterMessage(ref Message message) {
        if (message.Msg != 0x0100 && message.Msg != 0x0104) return false;
        form.Close();
        return true;
    }
}
'@
$form = New-Object Windows.Forms.Form
$form.Text = 'Aardvarkland: Anthill'
$form.StartPosition = 'CenterScreen'
$form.ClientSize = New-Object Drawing.Size(565,410)
$form.MinimumSize = New-Object Drawing.Size(460,360)
$form.KeyPreview = $true
$form.MaximizeBox = $false
$form.MinimizeBox = $false
$heading = New-Object Windows.Forms.Label
$heading.Dock = 'Top'
$heading.Height = 45
$heading.TextAlign = 'MiddleCenter'
$heading.Font = New-Object Drawing.Font('Segoe UI',12,[Drawing.FontStyle]::Bold)
$heading.Text = 'Updated to v' + $env:ANTHILL_CHANGE_VERSION
$body = New-Object Windows.Forms.TextBox
$body.Dock = 'Fill'
$body.Multiline = $true
$body.ReadOnly = $true
$body.ScrollBars = 'Vertical'
$body.Font = New-Object Drawing.Font('Segoe UI',10)
$body.Text = $env:ANTHILL_CHANGE_NOTES.Replace([string][char]10,[Environment]::NewLine)
$footer = New-Object Windows.Forms.Button
$footer.Dock = 'Bottom'
$footer.Height = 42
$footer.Text = 'Press any key or click here to play'
$footer.Add_Click({ $form.Close() })
$form.Controls.Add($body)
$form.Controls.Add($footer)
$form.Controls.Add($heading)
$form.Add_Shown({ $form.Activate(); $body.SelectionStart = 0; $body.SelectionLength = 0 })
$keys = New-Object DismissUpdateNotes($form)
[Windows.Forms.Application]::AddMessageFilter($keys)
try { $null = $form.ShowDialog() } finally {
    [Windows.Forms.Application]::RemoveMessageFilter($keys)
    $form.Dispose()
}
"#;
    let status=std::process::Command::new(powershell)
        .creation_flags(0x0800_0000)
        .env("ANTHILL_CHANGE_VERSION",current)
        .env("ANTHILL_CHANGE_NOTES",message)
        .args(["-NoLogo","-NoProfile","-NonInteractive","-STA","-Command",script])
        .status()?;
    if status.success() { Ok(()) } else { Err(io::Error::other("Could not display update notes")) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_include_each_skipped_version_in_order() {
        let changes=notes(HISTORY,[0,1,6],[0,1,9]);
        let versions:Vec<_>=changes.lines().filter(|line|line.starts_with('v')).collect();
        assert_eq!(versions,["v0.1.7","v0.1.8","v0.1.9"]);
        assert!(notes(HISTORY,[0,1,9],[0,1,9]).is_empty());
    }
}
