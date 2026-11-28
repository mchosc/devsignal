use std::collections::BTreeMap;

use devsignal_core::activity::{LineCounts, excluded};

use crate::Error;

use super::{HISTORY, ObjectFormat, terminated};

type Paths<'a> = (&'a [u8], &'a [u8]);

pub(super) fn accumulate(
    bytes: &[u8],
    format: ObjectFormat,
    exclusions: &[String],
    totals: &mut LineCounts,
) -> Result<(), Error> {
    if bytes.is_empty() {
        return Ok(());
    }
    let mut fields = terminated(bytes, 0)?.split(|&b| b == 0).peekable();
    let mut modes = BTreeMap::<Paths<'_>, (bool, bool)>::new();
    while fields.peek().is_some_and(|field| field.starts_with(b":")) {
        let raw = fields
            .next()
            .and_then(|field| field.strip_prefix(b":"))
            .ok_or(HISTORY)?;
        let mut header = raw.split(|&b| b == b' ');
        let old_mode = regular(header.next().ok_or(HISTORY)?)?;
        let new_mode = regular(header.next().ok_or(HISTORY)?)?;
        format.require_oid(header.next().ok_or(HISTORY)?)?;
        format.require_oid(header.next().ok_or(HISTORY)?)?;
        let status = header.next().ok_or(HISTORY)?;
        if header.next().is_some() {
            return Err(HISTORY);
        }
        let old = fields
            .next()
            .filter(|path| !path.is_empty())
            .ok_or(HISTORY)?;
        let new = match status {
            b"A" | b"D" | b"M" | b"T" => old,
            [b'R', score @ ..]
                if !score.is_empty()
                    && score.len() <= 3
                    && score.iter().all(u8::is_ascii_digit) =>
            {
                fields
                    .next()
                    .filter(|path| !path.is_empty())
                    .ok_or(HISTORY)?
            }
            _ => return Err(HISTORY),
        };
        if modes.insert((old, new), (old_mode, new_mode)).is_some() {
            return Err(HISTORY);
        }
    }

    while let Some(record) = fields.next() {
        let mut record = record.splitn(3, |&b| b == b'\t');
        let add = record.next().ok_or(HISTORY)?;
        let del = record.next().ok_or(HISTORY)?;
        let file = record.next().ok_or(HISTORY)?;
        let (old, new) = if file.is_empty() {
            let old = fields
                .next()
                .filter(|part| !part.is_empty())
                .ok_or(HISTORY)?;
            let new = fields
                .next()
                .filter(|part| !part.is_empty())
                .ok_or(HISTORY)?;
            (old, new)
        } else {
            (file, file)
        };
        let (old_mode, new_mode) = modes.remove(&(old, new)).ok_or(HISTORY)?;
        if add == b"-" && del == b"-" {
            continue;
        }
        for (value, path, regular) in [(number(add)?, new, new_mode), (number(del)?, old, old_mode)]
        {
            if value > 0 && regular && !excluded(path, exclusions) {
                totals
                    .record(path, value)
                    .map_err(|_| Error::Activity("activity exceeds its numeric limit"))?;
            }
        }
    }
    if !modes.is_empty() {
        return Err(HISTORY);
    }
    Ok(())
}

fn regular(mode: &[u8]) -> Result<bool, Error> {
    match mode {
        b"100644" | b"100755" => Ok(true),
        b"000000" | b"120000" | b"160000" => Ok(false),
        _ => Err(HISTORY),
    }
}

fn number(value: &[u8]) -> Result<u64, Error> {
    if value.is_empty() || !value.iter().all(u8::is_ascii_digit) {
        return Err(HISTORY);
    }
    std::str::from_utf8(value)
        .map_err(|_| HISTORY)?
        .parse()
        .map_err(|_| HISTORY)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncated_duplicate_or_unpaired_records_fail() {
        let zero = "0".repeat(40);
        let raw = format!(":000000 100644 {zero} {zero} A\0code.rs\0");
        for data in [
            raw.clone(),
            format!("{raw}{raw}"),
            format!("{raw}1\t0\tother.rs\0"),
            format!("{raw}1\t0\tcode.rs"),
            format!("{raw}-\t1\tcode.rs\0"),
        ] {
            assert!(
                accumulate(
                    data.as_bytes(),
                    ObjectFormat::Sha1,
                    &[],
                    &mut LineCounts::new(false)
                )
                .is_err()
            );
        }
    }
}
