//! Canonical JSON used by the pinned Python exporter, including the spelling of float exponents.
use super::*;
use sha2::{Digest, Sha256};
use std::io::Write;

pub fn hash(v: &Value) -> Result<String> {
    let mut digest = Sha256::new();
    write(v, &mut digest)?;
    Ok(format!("{:x}", digest.finalize()))
}
fn write(v: &Value, out: &mut impl Write) -> Result<()> {
    match v {
        Value::Array(values) => {
            out.write_all(b"[")?;
            for (i, x) in values.iter().enumerate() {
                if i > 0 {
                    out.write_all(b",")?;
                }
                write(x, out)?;
            }
            out.write_all(b"]")?;
        }
        Value::Object(object) => {
            out.write_all(b"{")?;
            let mut keys: Vec<_> = object.keys().collect();
            keys.sort_unstable();
            for (i, k) in keys.into_iter().enumerate() {
                if i > 0 {
                    out.write_all(b",")?;
                }
                serde_json::to_writer(&mut *out, k)?;
                out.write_all(b":")?;
                write(&object[k], out)?;
            }
            out.write_all(b"}")?;
        }
        Value::Number(n) if n.is_f64() => {
            let repr = n.to_string();
            if let Some((mantissa, exponent)) = repr.split_once('e') {
                let e = exponent
                    .parse::<i32>()
                    .map_err(|_| bad("invalid JSON exponent"))?;
                if (-4..16).contains(&e) {
                    let negative = mantissa.starts_with('-');
                    let digits = mantissa.trim_start_matches('-').replace('.', "");
                    let dot = (1 + e) as isize;
                    if negative {
                        out.write_all(b"-")?;
                    }
                    if dot <= 0 {
                        write!(out, "0.{}{}", "0".repeat((-dot) as usize), digits)?;
                    } else if dot as usize >= digits.len() {
                        write!(
                            out,
                            "{}{}.0",
                            digits,
                            "0".repeat(dot as usize - digits.len())
                        )?;
                    } else {
                        write!(
                            out,
                            "{}.{}",
                            &digits[..dot as usize],
                            &digits[dot as usize..]
                        )?;
                    }
                } else {
                    write!(out, "{mantissa}e{e:+03}")?;
                }
            } else {
                let unsigned = repr.trim_start_matches('-');
                let fixed = unsigned.split('.').next().unwrap_or(unsigned);
                if fixed.len() > 16 || unsigned.starts_with("0.0000") && n.as_f64() != Some(0.0) {
                    let scientific =
                        format!("{:e}", n.as_f64().ok_or_else(|| bad("invalid JSON float"))?);
                    let (m, p) = scientific
                        .split_once('e')
                        .ok_or_else(|| bad("invalid float spelling"))?;
                    write!(
                        out,
                        "{m}e{:+03}",
                        p.parse::<i32>().map_err(|_| bad("invalid exponent"))?
                    )?;
                } else {
                    out.write_all(repr.as_bytes())?;
                }
            }
        }
        _ => serde_json::to_writer(&mut *out, v)?,
    }
    Ok(())
}
