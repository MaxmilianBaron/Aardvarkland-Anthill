use std::io;

pub const MAX_NOTES_BYTES: u64 = 48 * 1024;
pub const ACCEPT: i32 = 20;
pub const SKIP: i32 = 21;

pub fn version(text: &str) -> Option<[u32; 3]> {
    let mut parts = text.trim().trim_start_matches('v').split('.');
    let result = [parts.next()?.parse().ok()?, parts.next()?.parse().ok()?, parts.next()?.parse().ok()?];
    parts.next().is_none().then_some(result)
}

pub fn notes(history: &str, from: [u32; 3], through: [u32; 3]) -> String {
    let mut entries: Vec<_> = history
        .split("## ")
        .filter_map(|section| {
            let (heading, body) = section.split_once('\n')?;
            let number = version(heading)?;
            (from < number && number <= through).then_some((number, heading.trim(), body.trim()))
        })
        .collect();
    entries.sort_by_key(|entry| entry.0);
    entries.into_iter().map(|(_, heading, body)| format!("{heading}\n{body}")).collect::<Vec<_>>().join("\n\n")
}

#[allow(dead_code)]
pub fn choice(exit: Option<i32>) -> io::Result<bool> {
    match exit {
        Some(ACCEPT) => Ok(true),
        Some(SKIP) => Ok(false),
        _ => Err(io::Error::other("The game cannot display the update screen")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_explicit_update_consent_is_accepted() {
        assert!(choice(Some(ACCEPT)).unwrap());
        assert!(!choice(Some(SKIP)).unwrap());
        assert!(choice(Some(0)).is_err());
        assert!(choice(None).is_err());
    }
}
