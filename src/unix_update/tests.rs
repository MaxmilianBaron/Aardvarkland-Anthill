use super::*;

fn manifest(tag: &str) -> String {
    format!(
        "anthill-update-2-{CHANNEL}\n{tag}\n{}\n{}\nNew release.\n",
        "a".repeat(64),
        "f".repeat(64)
    )
}

#[test]
fn rejects_malformed_or_cross_platform_updates() {
    let valid = manifest("v1.2.30");
    assert_eq!(
        Release::parse(valid.as_bytes()).unwrap().version,
        [1, 2, 30]
    );
    for text in [
        valid.replace(CHANNEL, "other"),
        valid.replace("aaaa", "xyz"),
        manifest("v01.2.30"),
        manifest("1.2.30"),
        manifest("v1.2.30/other"),
        valid.replace("New", "\0"),
    ] {
        assert!(Release::parse(text.as_bytes()).is_err());
    }
}

#[test]
fn no_download_for_current_or_older_version() {
    for tag in ["v0.2.0", "v0.1.99"] {
        let tmp = Temp::new(&std::env::temp_dir()).unwrap();
        let found = check(
            &tmp.0,
            Path::new("unused"),
            [0, 2, 0],
            |url, dest, limit| {
                assert_eq!(
                    url,
                    format!("latest/download/Aardvarkland-Anthill-Update-v2-{CHANNEL}.txt")
                );
                assert_eq!(limit, MAX_NOTES);
                fs::write(dest, manifest(tag))
            },
        )
        .unwrap();
        assert!(found.is_none());
    }
}

#[cfg(not(target_arch = "arm"))]
#[test]
fn embedded_public_key_loads() {
    let tmp = Temp::new(&std::env::temp_dir()).unwrap();
    let key = tmp.0.join("key.pem");
    fs::write(&key, PIN).unwrap();
    run(Command::new("/usr/bin/openssl")
        .args(["rsa", "-pubin", "-noout", "-in"])
        .arg(key))
    .unwrap();
}

#[test]
#[ignore = "runs against the final distribution package"]
fn signed_package_roundtrip() {
    let tmp = Temp::new(&std::env::temp_dir()).unwrap();
    let root = &tmp.0;
    let archive = PathBuf::from(std::env::var_os("ANTHILL_TEST_PACKAGE").unwrap());
    let binary = PathBuf::from(std::env::var_os("ANTHILL_TEST_BINARY").unwrap());
    let private = root.join("test.pem");
    let public = root.join("public.pem");
    let text = root.join("notes.txt");
    let sig = root.join("signature");
    let tag = concat!("v", env!("CARGO_PKG_VERSION"));
    let previous = [0, 2, 0];
    let notes = format!(
        "anthill-update-2-{CHANNEL}\n{tag}\n{}\n{}\nNew release.\n",
        digest(&archive).unwrap(),
        digest(&binary).unwrap()
    );
    fs::write(&text, &notes).unwrap();
    let openssl = || Command::new("/usr/bin/openssl");
    run(openssl().args(["genrsa", "-out"]).arg(&private).arg("3072")).unwrap();
    run(openssl()
        .args(["rsa", "-in"])
        .arg(&private)
        .args(["-pubout", "-out"])
        .arg(&public))
    .unwrap();
    run(openssl()
        .args(["dgst", "-sha256", "-sign"])
        .arg(&private)
        .arg("-out")
        .arg(&sig)
        .arg(&text))
    .unwrap();

    let fetch = |url: &str, path: &Path, limit: u64| {
        let name = format!("Aardvarkland-Anthill-Update-v2-{CHANNEL}");
        if url == format!("latest/download/{name}.txt") {
            assert_eq!(limit, MAX_NOTES);
            fs::copy(&text, path)?;
        } else {
            assert_eq!(url, format!("download/{tag}/{name}.sig"));
            assert_eq!(limit, 384);
            fs::copy(&sig, path)?;
        }
        Ok(())
    };
    let stage = Temp::new(root).unwrap();
    let release = check(&stage.0, &public, previous, fetch).unwrap().unwrap();
    assert_eq!(release.notes, "New release.");
    let pin = root.join("official.pem");
    fs::write(&pin, PIN).unwrap();
    assert!(authenticate(&stage.0, &pin).is_err());
    fs::write(&text, notes.replace("New", "Fake")).unwrap();
    let other = Temp::new(root).unwrap();
    assert!(check(&other.0, &public, previous, fetch).is_err());
    let [a, b] = slots(root);
    assert!(install(other, &b, &release, |_, out, _| fs::write(
        out,
        b"bad download"
    ))
    .is_err());
    assert!(!b.exists());

    let save = root.join("campaign-v1.txt");
    let original = b"aardvarkland-3 last-spillway 47 31 273 68 3 269.75 active 1,2,3 backpack\n";
    fs::write(&save, original).unwrap();
    let probe = |exe: &Path| {
        let result = Command::new(exe)
            .env("AARDVARKLAND_SAVE_DIR", root)
            .arg("--probe-checkpoint")
            .output()
            .unwrap();
        assert!(result.status.success());
        String::from_utf8(result.stdout).unwrap()
    };
    let before = probe(&binary);
    assert!(before.contains("hp: 47") && before.contains("ammo: 273"));
    let exe = install(stage, &a, &release, |url, out, max| {
        assert_eq!(url, format!("download/{tag}/{}", package::name()));
        assert!(archive.metadata()?.len() <= max);
        fs::copy(&archive, out).map(|_| ())
    })
    .unwrap();
    assert_eq!(cached(root, &public, previous).as_ref(), Some(&exe));
    assert_eq!(cached(root, &public, release.version), None);
    assert_eq!(probe(&exe), before);
    assert_eq!(fs::read(&save).unwrap(), original);
    fs::remove_file(&exe).unwrap();
    fs::write(&exe, b"damaged").unwrap();
    assert_eq!(cached(root, &public, previous), None);
}
