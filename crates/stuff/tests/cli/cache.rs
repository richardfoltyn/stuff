use super::{CliTest, command};
use std::fs;

#[test]
fn cache_hits_and_invalidation() {
    let test = CliTest::new();
    let path = test.0.join("file.do");
    test.write("file.do", "display 1\n");
    let cache = test.0.join(".stuff_cache");
    let check = |args: &[&str], status, hits| {
        let output = test.run(args, b"", status);
        let debug = String::from_utf8(output.stderr).unwrap();
        assert!(
            debug.contains(&format!("Cache hits: {hits}")),
            "{args:?} {debug}"
        );
        output.stdout
    };
    let args = ["check", "-v"];
    let uncached = test.run(&["check", "-n"], b"", 0);
    assert!(!cache.exists());
    assert_eq!(check(&args, 0, 0), uncached.stdout);
    assert!(cache.join("CACHEDIR.TAG").is_file() && cache.join(".gitignore").is_file());
    assert_eq!(check(&args, 0, 1), uncached.stdout);
    check(&["check", "-v", "--diff"], 0, 0);
    let modified = path.metadata().unwrap().modified().unwrap();
    test.write("file.do", "sum price\n");
    fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(modified)
        .unwrap();
    let expected = test.run(&["check", "--no-cache"], b"", 1).stdout;
    assert_eq!(check(&args, 1, 0), expected);
    assert_eq!(check(&args, 1, 0), expected);
    let ignore = ["check", "-v", "--ignore=ABR"];
    check(&ignore, 0, 0);
    check(&ignore, 0, 1);
    check(&args, 1, 0);
    test.write("file.do", "sum price // noqa\n");
    check(&args, 0, 0);
    check(&args, 0, 1);
    check(&["check", "-v", "--ignore-noqa"], 1, 0);
    test.run(&["check", "--fix", "--ignore-noqa"], b"", 0);
    assert_eq!(fs::read(&path).unwrap(), b"summarize price // noqa\n");
    check(&args, 0, 0);
    check(&args, 0, 1);
    for entry in fs::read_dir(cache.join(env!("CARGO_PKG_VERSION"))).unwrap() {
        fs::write(entry.unwrap().path(), b"truncated").unwrap();
    }
    check(&args, 0, 0);
    check(&args, 0, 1);
}

#[test]
fn cache_hits_survive_expiration_when_saving_new_results() {
    let test = CliTest::new();
    for file in ["active.do", "idle.do", "new.do"] {
        test.write(file, "display 1\n");
    }
    test.run(&["check", "active.do", "idle.do"], b"", 0);
    let dir = test.0.join(".stuff_cache").join(env!("CARGO_PKG_VERSION"));
    let shard = fs::read_dir(dir).unwrap().next().unwrap().unwrap().path();
    let mut entries: serde_json::Value =
        serde_json::from_slice(&fs::read(&shard).unwrap()).unwrap();
    let entries = entries.as_object_mut().unwrap();
    assert_eq!(entries.len(), 2);
    for entry in entries.values_mut() {
        entry["last_seen"] = 0.into();
    }
    let aged = serde_json::to_vec(entries).unwrap();

    let check_hits = |files: &[&str], expected: usize| {
        let output = test.run(files, b"", 0);
        let debug = String::from_utf8_lossy(&output.stderr);
        assert!(
            debug.contains(&format!("Cache hits: {expected} ")),
            "{debug}"
        );
    };
    // Both a mixed hit/miss and an all-hit run must renew an old entry.
    fs::write(&shard, &aged).unwrap();
    check_hits(&["check", "-v", "active.do", "new.do"], 1);
    check_hits(&["check", "-v", "active.do", "new.do"], 2);
    check_hits(&["check", "-v", "idle.do"], 0);

    fs::write(&shard, &aged).unwrap();
    check_hits(&["check", "-v", "active.do"], 1);
    let refreshed = fs::read(&shard).unwrap();
    assert_ne!(refreshed, aged);
    check_hits(&["check", "-v", "active.do"], 1);
    assert_eq!(fs::read(&shard).unwrap(), refreshed);
    check_hits(&["check", "-v", "new.do"], 0);
    check_hits(&["check", "-v", "active.do"], 1);
}

#[test]
fn format_cache_and_settings() {
    let test = CliTest::new();
    test.write("nested/file.do", "if 1 {\ndisplay 1\n}\n");
    test.write("nested/stuff.toml", "cache-dir='results'\nindent-width=2\n");
    let path = test.0.join("nested/file.do");
    let args = ["format", "-v", "--exit-non-zero-on-format"];
    test.run(&args, b"", 1);
    assert!(test.0.join("nested/results").exists());
    assert_eq!(fs::read(&path).unwrap(), b"if 1 {\n  display 1\n}\n");
    assert!(
        String::from_utf8(test.run(&args, b"", 0).stderr)
            .unwrap()
            .contains("Cache hits: 1")
    );
    test.write("nested/stuff.toml", "cache-dir='results'\nindent-width=4\n");
    test.run(&args, b"", 1);
    assert_eq!(fs::read(&path).unwrap(), b"if 1 {\n    display 1\n}\n");
    test.run(&["format", "--check", "--cache-dir=custom"], b"", 0);
    assert!(test.0.join("custom").is_dir());
    test.run(&["format", "--diff", "--cache-dir=off", "-n"], b"", 0);
    assert!(!test.0.join("off").exists());
}

#[test]
fn magic_trailing_semicolon_inheritance_override_and_cache() {
    let test = CliTest::new();
    test.write(
        "base.toml",
        "[format]\nskip-magic-trailing-semicolon=true\n",
    );
    test.write("stuff.toml", "extend='base.toml'\n");
    test.write("file.do", "#d ;\ngen x = 1\n    ;\n#d cr\n");
    let args = [
        "format",
        "--check",
        "-v",
        "--config",
        "format.skip-magic-trailing-semicolon=false",
    ];
    test.run(&args, b"", 0);
    let cached = test.run(&args, b"", 0);
    assert!(String::from_utf8_lossy(&cached.stderr).contains("Cache hits: 1"));
    // The inherited opt-out must not reuse the clean result of the override.
    test.run(&["format", "--check"], b"", 1);
}

#[test]
fn cache_environment_and_clean() {
    let test = CliTest::new();
    test.write("ok.do", "display 1\n");
    for name in ["check", "format"] {
        test.run(&[name, "--stdin-filename=ok.do"], b"display 1\n", 0);
        let result = command()
            .arg(name)
            .current_dir(&test.0)
            .env("STUFF_NO_CACHE", "true")
            .output()
            .unwrap();
        assert!(result.status.success());
    }
    assert!(!test.0.join(".stuff_cache").exists());
    let result = command()
        .arg("check")
        .current_dir(&test.0)
        .env("STUFF_CACHE_DIR", "custom")
        .output()
        .unwrap();
    assert!(result.status.success() && test.0.join("custom").exists());
    test.write("nested/stuff.toml", "");
    test.write("nested/b.do", "display 1\n");
    test.run(&["check"], b"", 0);
    let cache = test.0.join(".stuff_cache");
    let nested = test.0.join("nested/.stuff_cache");
    assert!(cache.is_dir() && nested.is_dir());
    let result = test.run(&["clean"], b"", 0);
    assert_eq!(String::from_utf8(result.stderr).unwrap().lines().count(), 2);
    assert!(!cache.exists() && !nested.exists() && test.0.join("custom").is_dir());
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(test.0.join("custom"), &cache).unwrap();
        test.run(&["clean", "-q"], b"", 0);
        assert!(cache.is_symlink() && test.0.join("custom").is_dir());
    }
}

#[cfg(unix)]
#[test]
fn clean_skips_unreadable_directories() {
    use std::os::unix::fs::PermissionsExt;

    let test = CliTest::new();
    let cache = test.0.join("nested/.stuff_cache");
    fs::create_dir_all(&cache).unwrap();
    let blocked = test.0.join("blocked");
    fs::create_dir(&blocked).unwrap();
    let permissions = fs::metadata(&blocked).unwrap().permissions();
    fs::set_permissions(&blocked, fs::Permissions::from_mode(0o000)).unwrap();
    // Privileged processes may still read a directory with mode 000.
    if fs::read_dir(&blocked).is_ok() {
        fs::set_permissions(&blocked, permissions).unwrap();
        return;
    }

    let output = command().arg("clean").current_dir(&test.0).output();
    fs::set_permissions(&blocked, permissions).unwrap();
    let output = output.unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(!cache.exists());
}

#[cfg(unix)]
#[test]
fn cache_links_cannot_hide_source_files() {
    use std::os::unix::fs::symlink;

    let test = CliTest::new();
    fs::create_dir(test.0.join(".git")).unwrap();
    test.write("src/a.do", "sum x\n");
    let src = test.0.join("src");
    let cache = test.0.join(".stuff_cache");
    symlink(&src, &cache).unwrap();
    for _ in 0..2 {
        let output = test.run(&["check"], b"", 1);
        assert!(String::from_utf8_lossy(&output.stdout).contains("ABR001"));
        assert!(String::from_utf8_lossy(&output.stderr).contains("cache symlink"));
    }
    test.run(&["check", "--no-cache"], b"", 1);
    assert!(cache.is_symlink());
    assert_eq!(fs::read_dir(&src).unwrap().count(), 1);

    let missing = test.0.join("missing");
    symlink(&missing, test.0.join("custom")).unwrap();
    test.run(&["format", "--check", "--cache-dir=custom"], b"", 0);
    assert!(!missing.exists());

    let custom = test.0.join("other");
    fs::create_dir(&custom).unwrap();
    symlink(&src, custom.join(env!("CARGO_PKG_VERSION"))).unwrap();
    test.run(&["format", "--check", "--cache-dir=other"], b"", 0);
    assert_eq!(fs::read_dir(&src).unwrap().count(), 1);
    assert_eq!(fs::read_to_string(src.join("a.do")).unwrap(), "sum x\n");
}

#[test]
fn cached_and_uncached_parallel_order() {
    let test = CliTest::new();
    for index in 0..32 {
        test.write(
            &format!("data/{index:02}.do"),
            if index % 2 == 0 {
                "display 1\n"
            } else {
                "reg y x, nocons\n"
            },
        );
    }
    let args = ["check", "--output-format=json-lines"];
    let expected = test.run(
        &["check", "--output-format=json-lines", "--no-cache"],
        b"",
        1,
    );
    assert_eq!(
        String::from_utf8_lossy(&expected.stdout).lines().count(),
        32
    );
    for _ in 0..3 {
        let output = test.run(&args, b"", 1);
        assert_eq!(output.stdout, expected.stdout);
        assert_eq!(output.stderr, expected.stderr);
    }
}
