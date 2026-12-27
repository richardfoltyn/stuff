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
