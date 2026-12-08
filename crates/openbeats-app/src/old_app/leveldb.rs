//! A read-only LevelDB reader, enough to find one key in the folder WebView2
//! keeps localStorage in. It reads the write-ahead logs (`*.log`) and the
//! sorted tables (`*.ldb`, `*.sst`, Snappy-compressed or not) and returns the
//! newest value written for the key. Format references:
//! <https://github.com/google/leveldb/blob/main/doc/log_format.md>,
//! <https://github.com/google/leveldb/blob/main/doc/table_format.md> and
//! <https://github.com/google/snappy/blob/main/format_description.txt>.

use std::path::Path;

/// One write: its sequence number and the value, or `None` for a delete.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub seq: u64,
    pub value: Option<Vec<u8>>,
}

/// Largest file read; WebView2's localStorage files are far smaller.
const MAX_FILE: u64 = 256 * 1024 * 1024;

/// The newest entry whose key matches, across every log and table in `dir`.
pub fn find(dir: &Path, matches: impl Fn(&[u8]) -> bool) -> Result<Option<Entry>, String> {
    let mut best: Option<Entry> = None;
    let mut keep = |key: &[u8], entry: Entry| {
        if matches(key) && best.as_ref().is_none_or(|b| entry.seq > b.seq) {
            best = Some(entry);
        }
    };
    let read = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for item in read.flatten() {
        let path = item.path();
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if !matches!(ext, "log" | "ldb" | "sst") {
            continue;
        }
        if item.metadata().map(|m| m.len() > MAX_FILE).unwrap_or(true) {
            continue;
        }
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        // A damaged file is skipped; the others may still hold the key.
        let _ = if ext == "log" {
            read_log(&bytes, &mut keep)
        } else {
            read_table(&bytes, &mut keep)
        };
    }
    Ok(best)
}

/// Reads every write batch in a log file.
pub fn read_log(bytes: &[u8], keep: &mut dyn FnMut(&[u8], Entry)) -> Result<(), String> {
    const BLOCK: usize = 32_768;
    let mut record = Vec::new();
    let mut at = 0;
    while at + 7 <= bytes.len() {
        let left_in_block = BLOCK - at % BLOCK;
        if left_in_block < 7 {
            at += left_in_block;
            continue;
        }
        let len = u16::from_le_bytes([bytes[at + 4], bytes[at + 5]]) as usize;
        let kind = bytes[at + 6];
        let data = bytes
            .get(at + 7..at + 7 + len)
            .ok_or("log record runs short")?;
        at += 7 + len;
        match kind {
            // Full record.
            1 => batch(data, keep)?,
            // First, middle and last fragments.
            2 => record = data.to_vec(),
            3 => record.extend_from_slice(data),
            4 => {
                record.extend_from_slice(data);
                batch(&record, keep)?;
                record.clear();
            }
            // Zero padding at the end of a block, or a preallocated tail.
            _ => {
                at += left_in_block.saturating_sub(7 + len);
            }
        }
    }
    Ok(())
}

/// A write batch: sequence number, count, then puts and deletes.
fn batch(data: &[u8], keep: &mut dyn FnMut(&[u8], Entry)) -> Result<(), String> {
    if data.len() < 12 {
        return Err("short write batch".into());
    }
    let mut seq = u64::from_le_bytes(data[..8].try_into().unwrap());
    let count = u32::from_le_bytes(data[8..12].try_into().unwrap());
    let mut at = 12;
    for _ in 0..count {
        let tag = *data.get(at).ok_or("write batch runs short")?;
        at += 1;
        let key = slice(data, &mut at)?;
        let value = match tag {
            1 => Some(slice(data, &mut at)?.to_vec()),
            0 => None,
            _ => return Err("unknown write batch tag".into()),
        };
        keep(key, Entry { seq, value });
        seq += 1;
    }
    Ok(())
}

fn slice<'a>(data: &'a [u8], at: &mut usize) -> Result<&'a [u8], String> {
    let len = varint(data, at)? as usize;
    let s = data.get(*at..*at + len).ok_or("value runs short")?;
    *at += len;
    Ok(s)
}

fn varint(data: &[u8], at: &mut usize) -> Result<u64, String> {
    let mut v = 0u64;
    for shift in (0..64).step_by(7) {
        let byte = *data.get(*at).ok_or("varint runs short")?;
        *at += 1;
        v |= ((byte & 0x7f) as u64) << shift;
        if byte & 0x80 == 0 {
            return Ok(v);
        }
    }
    Err("varint too long".into())
}

/// Reads every entry in a sorted table file.
pub fn read_table(bytes: &[u8], keep: &mut dyn FnMut(&[u8], Entry)) -> Result<(), String> {
    const MAGIC: u64 = 0xdb47_7524_8b80_fb57;
    if bytes.len() < 48 || u64::from_le_bytes(bytes[bytes.len() - 8..].try_into().unwrap()) != MAGIC
    {
        return Err("not a table file".into());
    }
    let footer = &bytes[bytes.len() - 48..];
    let mut at = 0;
    let _meta = (varint(footer, &mut at)?, varint(footer, &mut at)?);
    let index = (varint(footer, &mut at)?, varint(footer, &mut at)?);
    let index = block(bytes, index)?;
    for (_, handle) in entries(&index)? {
        let mut at = 0;
        let data = block(
            bytes,
            (varint(&handle, &mut at)?, varint(&handle, &mut at)?),
        )?;
        for (key, value) in entries(&data)? {
            // An internal key ends with 8 bytes: sequence << 8 | kind.
            if key.len() < 8 {
                continue;
            }
            let (user, tag) = key.split_at(key.len() - 8);
            let tag = u64::from_le_bytes(tag.try_into().unwrap());
            keep(
                user,
                Entry {
                    seq: tag >> 8,
                    value: (tag & 0xff == 1).then_some(value),
                },
            );
        }
    }
    Ok(())
}

/// A block's contents, decompressed.
fn block(bytes: &[u8], (offset, size): (u64, u64)) -> Result<Vec<u8>, String> {
    let (offset, size) = (offset as usize, size as usize);
    let raw = bytes
        .get(offset..offset + size)
        .ok_or("block runs past the file")?;
    match bytes.get(offset + size) {
        Some(0) => Ok(raw.to_vec()),
        Some(1) => snappy(raw),
        _ => Err("unknown block compression".into()),
    }
}

/// The key/value entries of a block, keys rebuilt from shared prefixes.
fn entries(block: &[u8]) -> Result<Vec<(Vec<u8>, Vec<u8>)>, String> {
    if block.len() < 4 {
        return Err("short block".into());
    }
    let restarts = u32::from_le_bytes(block[block.len() - 4..].try_into().unwrap()) as usize;
    let end = block
        .len()
        .checked_sub(4 + restarts * 4)
        .ok_or("bad restart count")?;
    let mut out = Vec::new();
    let mut key: Vec<u8> = Vec::new();
    let mut at = 0;
    while at < end {
        let shared = varint(block, &mut at)? as usize;
        let unshared = varint(block, &mut at)? as usize;
        let value_len = varint(block, &mut at)? as usize;
        if shared > key.len() {
            return Err("bad shared key length".into());
        }
        key.truncate(shared);
        key.extend_from_slice(block.get(at..at + unshared).ok_or("key runs short")?);
        at += unshared;
        let value = block.get(at..at + value_len).ok_or("value runs short")?;
        at += value_len;
        out.push((key.clone(), value.to_vec()));
    }
    Ok(out)
}

/// Decompresses a raw Snappy block.
pub fn snappy(input: &[u8]) -> Result<Vec<u8>, String> {
    let mut at = 0;
    let len = varint(input, &mut at)? as usize;
    if len > MAX_FILE as usize {
        return Err("block too large".into());
    }
    let mut out: Vec<u8> = Vec::with_capacity(len);
    while at < input.len() {
        let tag = input[at];
        at += 1;
        let (copy_len, offset) = match tag & 3 {
            0 => {
                let mut n = (tag >> 2) as usize;
                if n >= 60 {
                    let bytes = n - 59;
                    let s = input.get(at..at + bytes).ok_or("literal runs short")?;
                    n = s.iter().rev().fold(0, |v, &b| (v << 8) | b as usize);
                    at += bytes;
                }
                let lit = input.get(at..at + n + 1).ok_or("literal runs short")?;
                out.extend_from_slice(lit);
                at += n + 1;
                continue;
            }
            1 => {
                let b = *input.get(at).ok_or("copy runs short")? as usize;
                at += 1;
                (
                    ((tag >> 2) & 7) as usize + 4,
                    ((tag as usize >> 5) << 8) | b,
                )
            }
            2 => {
                let s = input.get(at..at + 2).ok_or("copy runs short")?;
                at += 2;
                (
                    (tag >> 2) as usize + 1,
                    u16::from_le_bytes([s[0], s[1]]) as usize,
                )
            }
            _ => {
                let s = input.get(at..at + 4).ok_or("copy runs short")?;
                at += 4;
                (
                    (tag >> 2) as usize + 1,
                    u32::from_le_bytes(s.try_into().unwrap()) as usize,
                )
            }
        };
        if offset == 0 || offset > out.len() || out.len() + copy_len > len {
            return Err("bad copy in compressed block".into());
        }
        let start = out.len() - offset;
        for i in 0..copy_len {
            out.push(out[start + i]);
        }
    }
    if out.len() != len {
        return Err("compressed block has the wrong length".into());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put_varint(out: &mut Vec<u8>, mut v: u64) {
        while v >= 0x80 {
            out.push(v as u8 | 0x80);
            v >>= 7;
        }
        out.push(v as u8);
    }

    #[test]
    fn snappy_literals_and_copies() {
        // "abcd" then a 1-byte-offset copy of 8 bytes at offset 4 = "abcdabcdabcd".
        let mut c = vec![12];
        c.push(3 << 2);
        c.extend_from_slice(b"abcd");
        c.push(1 | ((8 - 4) << 2));
        c.push(4);
        assert_eq!(snappy(&c).unwrap(), b"abcdabcdabcd");
        // A 2-byte-offset copy.
        let c = vec![6, 1 << 2, b'x', b'y', 2 | (3 << 2), 2, 0];
        assert_eq!(snappy(&c).unwrap(), b"xyxyxy");
        // Wrong length, bad offset.
        assert!(snappy(&[5, 0, b'a']).is_err());
        assert!(snappy(&[4, 0, b'a', 1, 9]).is_err());
    }

    fn batch_bytes(seq: u64, ops: &[(&[u8], Option<&[u8]>)]) -> Vec<u8> {
        let mut b = seq.to_le_bytes().to_vec();
        b.extend_from_slice(&(ops.len() as u32).to_le_bytes());
        for (k, v) in ops {
            b.push(v.is_some() as u8);
            put_varint(&mut b, k.len() as u64);
            b.extend_from_slice(k);
            if let Some(v) = v {
                put_varint(&mut b, v.len() as u64);
                b.extend_from_slice(v);
            }
        }
        b
    }

    fn log_record(kind: u8, data: &[u8]) -> Vec<u8> {
        let mut r = vec![0, 0, 0, 0];
        r.extend_from_slice(&(data.len() as u16).to_le_bytes());
        r.push(kind);
        r.extend_from_slice(data);
        r
    }

    #[test]
    fn logs_keep_the_newest_write_and_fragments_join() {
        let first = batch_bytes(10, &[(b"k", Some(b"old")), (b"other", Some(b"x"))]);
        let second = batch_bytes(12, &[(b"k", Some(b"new"))]);
        let mut log = log_record(1, &first);
        let (a, b) = second.split_at(5);
        log.extend(log_record(2, a));
        log.extend(log_record(4, b));
        let mut seen = Vec::new();
        read_log(&log, &mut |k, e| seen.push((k.to_vec(), e))).unwrap();
        let k: Vec<_> = seen.iter().filter(|(k, _)| k == b"k").collect();
        assert_eq!(k.len(), 2);
        assert_eq!(
            k[1].1,
            Entry {
                seq: 12,
                value: Some(b"new".to_vec())
            }
        );
        assert_eq!(seen.iter().find(|(k, _)| k == b"other").unwrap().1.seq, 11);
    }

    /// A one-block table with no compression, built by hand.
    fn table(entries: &[(&[u8], u64, u8, &[u8])]) -> Vec<u8> {
        let mut data = Vec::new();
        for (key, seq, kind, value) in entries {
            let mut internal = key.to_vec();
            internal.extend_from_slice(&((seq << 8) | *kind as u64).to_le_bytes());
            put_varint(&mut data, 0);
            put_varint(&mut data, internal.len() as u64);
            put_varint(&mut data, value.len() as u64);
            data.extend_from_slice(&internal);
            data.extend_from_slice(value);
        }
        data.extend_from_slice(&0u32.to_le_bytes());
        data.extend_from_slice(&1u32.to_le_bytes());
        let mut file = data.clone();
        file.extend_from_slice(&[0, 0, 0, 0, 0]);
        let mut handle = Vec::new();
        put_varint(&mut handle, 0);
        put_varint(&mut handle, data.len() as u64);
        let index_at = file.len();
        let mut index = Vec::new();
        put_varint(&mut index, 0);
        put_varint(&mut index, 1);
        put_varint(&mut index, handle.len() as u64);
        index.push(b'z');
        index.extend_from_slice(&handle);
        index.extend_from_slice(&0u32.to_le_bytes());
        index.extend_from_slice(&1u32.to_le_bytes());
        file.extend_from_slice(&index);
        file.extend_from_slice(&[0, 0, 0, 0, 0]);
        let mut footer = Vec::new();
        put_varint(&mut footer, 0);
        put_varint(&mut footer, 0);
        put_varint(&mut footer, index_at as u64);
        put_varint(&mut footer, index.len() as u64);
        footer.resize(40, 0);
        footer.extend_from_slice(&0xdb47_7524_8b80_fb57u64.to_le_bytes());
        file.extend_from_slice(&footer);
        file
    }

    #[test]
    fn tables_and_logs_together_give_the_newest_value() {
        let dir = std::env::temp_dir().join(format!("synthra-ldb-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("000005.ldb"),
            table(&[(b"k", 3, 1, b"from table"), (b"z", 4, 1, b"zz")]),
        )
        .unwrap();
        assert_eq!(
            find(&dir, |k| k == b"k").unwrap().unwrap().value.unwrap(),
            b"from table"
        );
        std::fs::write(
            dir.join("000007.log"),
            log_record(1, &batch_bytes(9, &[(b"k", Some(b"from log"))])),
        )
        .unwrap();
        assert_eq!(
            find(&dir, |k| k == b"k").unwrap().unwrap().value.unwrap(),
            b"from log"
        );
        // A later delete wins over both.
        std::fs::write(
            dir.join("000008.log"),
            log_record(1, &batch_bytes(20, &[(b"k", None)])),
        )
        .unwrap();
        assert_eq!(find(&dir, |k| k == b"k").unwrap().unwrap().value, None);
        assert_eq!(find(&dir, |k| k == b"missing").unwrap(), None);
        // A damaged file is skipped rather than failing the search.
        std::fs::write(dir.join("000009.ldb"), b"garbage").unwrap();
        assert_eq!(find(&dir, |k| k == b"z").unwrap().unwrap().seq, 4);
    }
}
