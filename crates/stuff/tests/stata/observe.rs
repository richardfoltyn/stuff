//! Read the framed text emitted by observe.do. Only numeric estimates use a
//! tolerance. Dimensions, labels, missing codes and sample membership are exact.
use super::Case;
use anyhow::{Context, Result, ensure};
use std::{collections::BTreeMap, fs, path::Path, str::Lines};

#[derive(Clone, Debug, PartialEq)]
enum Value {
    Estimate(f64),
    Exact(String),
}

#[derive(Clone, Default)]
pub(super) struct Observations {
    fields: BTreeMap<String, Value>,
    exports: BTreeMap<String, Vec<u8>>,
}

fn next<'a>(lines: &mut Lines<'a>) -> Result<&'a str> {
    lines.next().context("truncated observations")
}

fn number(text: &str, tolerant: bool) -> Result<Value> {
    if text == "." || matches!(text.as_bytes(), [b'.', b'a'..=b'z']) {
        return Ok(Value::Exact(text.to_owned()));
    }
    let n: f64 = text.parse()?;
    ensure!(n.is_finite(), "non-finite estimate {text}");
    Ok(if tolerant {
        Value::Estimate(n)
    } else {
        Value::Exact(text.to_owned())
    })
}

impl Observations {
    fn insert(&mut self, key: String, value: Value) -> Result<()> {
        ensure!(!self.fields.contains_key(&key), "duplicate {key}");
        self.fields.insert(key, value);
        Ok(())
    }

    fn matrix(&mut self, key: &str, lines: &mut Lines<'_>) -> Result<()> {
        let shape = next(lines)?;
        let (r, c) = shape.split_once(' ').context("missing matrix dimensions")?;
        let (rows, cols) = (r.parse::<usize>()?, c.parse::<usize>()?);
        ensure!(rows > 0 && cols > 0, "empty {key}");
        self.insert(format!("{key}.shape"), Value::Exact(shape.into()))?;
        for (axis, count) in [("row", rows), ("column", cols)] {
            for i in 1..=count {
                let label = next(lines)?;
                ensure!(label.contains('\t'), "missing {key} {axis} label {i}");
                self.insert(format!("{key}.{axis}[{i}]"), Value::Exact(label.into()))?;
            }
        }
        for i in 1..=rows {
            for j in 1..=cols {
                self.insert(format!("{key}[{i},{j}]"), number(next(lines)?, true)?)?;
            }
        }
        Ok(())
    }

    fn column(&mut self, key: &str, lines: &mut Lines<'_>, tolerant: bool) -> Result<()> {
        let count = next(lines)?.parse::<usize>()?;
        let meta = next(lines)?;
        let parts: Vec<_> = meta.split('\t').collect();
        ensure!(
            count > 0 && parts.len() >= 5 && parts.len() % 2 == 1,
            "invalid {key} metadata"
        );
        self.insert(format!("{key}.metadata"), Value::Exact(meta.into()))?;
        for i in 1..=count {
            let text = next(lines)?;
            let value = if parts[1].starts_with("str") {
                Value::Exact(text.into())
            } else {
                number(text, tolerant)?
            };
            self.insert(format!("{key}[{i}]"), value)?;
        }
        Ok(())
    }

    pub(super) fn read(dir: &Path, case: &Case) -> Result<Self> {
        let mut result = Self::default();
        let data = fs::read_to_string(dir.join("observations.txt"))?;
        let mut lines = data.lines();
        for (kind, names) in [
            ("scalar", &case.scalars),
            ("matrix", &case.matrices),
            ("variable", &case.variables),
        ] {
            for name in names {
                let key = format!("{kind} {name}");
                ensure!(next(&mut lines)? == key, "missing {key}");
                match kind {
                    "scalar" => result.insert(key, number(next(&mut lines)?, true)?)?,
                    "matrix" => result.matrix(&key, &mut lines)?,
                    _ => result.column(&key, &mut lines, case.approximate.contains(name))?,
                }
            }
        }
        ensure!(lines.next().is_none(), "undeclared observations");
        for (file, required) in &case.exports {
            let bytes = fs::read(dir.join(file)).with_context(|| format!("missing {file}"))?;
            ensure!(!bytes.is_empty(), "empty {file}");
            for text in required {
                ensure!(
                    String::from_utf8_lossy(&bytes).contains(text),
                    "{file} lacks {text:?}"
                );
            }
            result.exports.insert(file.clone(), bytes);
        }
        ensure!(
            !result.fields.is_empty() || !result.exports.is_empty(),
            "no observations"
        );
        Ok(result)
    }

    pub(super) fn control(&self, case: &Case) -> Result<()> {
        let mut changed = self.clone();
        let table = changed
            .exports
            .get_mut("table.tsv")
            .context("missing pilot table")?;
        let i = table
            .windows(5)
            .position(|w| w == b"2.000")
            .context("missing slope")?;
        table[i] = b'9';
        ensure!(
            self.compare(&changed, case).is_err(),
            "accepted changed table cell"
        );
        Ok(())
    }

    pub(super) fn compare(&self, other: &Self, case: &Case) -> Result<()> {
        for (key, expected) in &self.fields {
            let actual = other
                .fields
                .get(key)
                .with_context(|| format!("missing {key}"))?;
            let equal = match (expected, actual) {
                (Value::Estimate(a), Value::Estimate(b)) => {
                    (a - b).abs() <= case.absolute + case.relative * a.abs().max(b.abs())
                }
                _ => expected == actual,
            };
            ensure!(equal, "{key}: expected {expected:?}, found {actual:?}");
        }
        ensure!(
            self.fields.len() == other.fields.len(),
            "extra observations"
        );
        for (file, expected) in &self.exports {
            let actual = other
                .exports
                .get(file)
                .with_context(|| format!("missing {file}"))?;
            if expected != actual {
                let offset = expected
                    .iter()
                    .zip(actual)
                    .take_while(|(a, b)| a == b)
                    .count();
                anyhow::bail!("{file} differs at byte {offset}");
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_changed_export_cell() {
        let mut before = Observations::default();
        let mut after = Observations::default();
        before
            .exports
            .insert("table.tsv".into(), b"x\t2.000\n".to_vec());
        after
            .exports
            .insert("table.tsv".into(), b"x\t2.100\n".to_vec());
        assert!(before.compare(&after, &Case::default()).is_err());
    }

    #[test]
    fn sample_values_and_labels_are_exact() -> Result<()> {
        let case = Case {
            absolute: 2.0,
            ..Case::default()
        };
        let collect = |raw: &str| {
            let mut observed = Observations::default();
            observed.column("variable sample", &mut raw.lines(), false)?;
            Ok::<_, anyhow::Error>(observed)
        };
        let original = "2\n1\tbyte\t%8.0g\tIncluded\tsample\t1\tYes\n0\n1";
        let reference = collect(original)?;
        for (old, new) in [("Yes", "No"), ("byte", "int"), ("0\n1", "1\n0")] {
            let changed = collect(&original.replace(old, new))?;
            assert!(reference.compare(&changed, &case).is_err());
        }
        Ok(())
    }

    #[test]
    fn compare_typed_observations() -> Result<()> {
        let case = Case {
            absolute: 1e-8,
            relative: 1e-6,
            ..Case::default()
        };
        let collect = |raw: &str| {
            let mut observed = Observations::default();
            observed.matrix("matrix b", &mut raw.lines())?;
            Ok::<_, anyhow::Error>(observed)
        };
        let reference = collect("1 2\n\ty\n\tx\n\tz\n2\n.a")?;
        reference.compare(&collect("1 2\n\ty\n\tx\n\tz\n2.000001\n.a")?, &case)?;
        for changed in [
            "1 2\n\ty\n\tx\n\tz\n2.01\n.a",
            "1 2\n\ty\n\tx\n\tz\n2\n.",
            "1 2\n\ty\n\tz\n\tx\n2\n.a",
        ] {
            assert!(reference.compare(&collect(changed)?, &case).is_err());
        }
        assert!(collect("1 2\n\ty\n\tx\n\tz\n2").is_err());
        assert!(number("NaN", true).is_err());
        Ok(())
    }
}
