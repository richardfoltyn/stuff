use std::fs;
use std::path::Path;

use serde::Deserialize;
use sha2::{Digest, Sha256};

#[derive(Deserialize)]
struct Manifest {
    package: Vec<Package>,
}

#[derive(Deserialize)]
struct Package {
    name: String,
    file: Vec<Fixture>,
}

#[derive(Deserialize)]
struct Fixture {
    path: String,
    sha256: String,
}

#[test]
fn pinned_ssc_sources() -> anyhow::Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/ssc");
    let manifest: Manifest = toml::from_str(&fs::read_to_string(root.join("manifest.toml"))?)?;
    let mut count = 0;
    for package in manifest.package {
        for fixture in package.file {
            let name = Path::new(&fixture.path).file_name().unwrap();
            let path = root.join(&package.name).join(name);
            let bytes = fs::read(&path)?;
            assert_eq!(
                format!("{:x}", Sha256::digest(bytes)),
                fixture.sha256,
                "{}",
                path.display()
            );
            count += 1;
        }
    }
    assert_eq!(count, 10);
    Ok(())
}
