//! A read-only reader for one SQLite table, enough to pull a value out of the
//! `ItemTable(key, value)` table WebKit keeps a page's localStorage in. It
//! walks the table's B-tree from the schema, follows overflow pages, and
//! applies a `-wal` file beside the database, so it sees what WebKit last
//! committed. Format reference: <https://www.sqlite.org/fileformat2.html>.

use std::collections::HashMap;

/// A value in a record.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Int(i64),
    Text(Vec<u8>),
    Blob(Vec<u8>),
}

pub struct Db {
    pages: HashMap<u32, Vec<u8>>,
    usable: usize,
}

/// Pages a damaged file could make us visit; a real localStorage database
/// has a few hundred at most.
const MAX_VISITS: usize = 200_000;

impl Db {
    /// Reads a database and, if given, its write-ahead log.
    pub fn open(bytes: &[u8], wal: Option<&[u8]>) -> Result<Self, String> {
        if bytes.len() < 100 || &bytes[..16] != b"SQLite format 3\0" {
            return Err("not an SQLite database".into());
        }
        let page_size = match u16::from_be_bytes([bytes[16], bytes[17]]) {
            1 => 65_536,
            n if n >= 512 && n.is_power_of_two() => n as usize,
            _ => return Err("bad page size".into()),
        };
        let reserved = bytes[20] as usize;
        let usable = page_size
            .checked_sub(reserved)
            .filter(|u| *u >= 480)
            .ok_or("bad reserved space")?;
        let mut pages = HashMap::new();
        for (i, page) in bytes.chunks_exact(page_size).enumerate() {
            pages.insert(i as u32 + 1, page.to_vec());
        }
        if let Some(wal) = wal {
            apply_wal(&mut pages, wal, page_size);
        }
        Ok(Self { pages, usable })
    }

    fn page(&self, n: u32) -> Result<&[u8], String> {
        self.pages
            .get(&n)
            .map(Vec::as_slice)
            .ok_or_else(|| format!("page {n} is missing"))
    }

    /// Every row of the table called `name`, as column values.
    pub fn rows(&self, name: &str) -> Result<Vec<Vec<Value>>, String> {
        // sqlite_schema: type, name, tbl_name, rootpage, sql.
        let schema = self.table_rows(1)?;
        let root = schema
            .iter()
            .find(|r| {
                r.first() == Some(&Value::Text(b"table".to_vec()))
                    && r.get(1) == Some(&Value::Text(name.as_bytes().to_vec()))
            })
            .and_then(|r| match r.get(3) {
                Some(Value::Int(n)) if *n > 0 => Some(*n as u32),
                _ => None,
            })
            .ok_or_else(|| format!("no table {name}"))?;
        self.table_rows(root)
    }

    fn table_rows(&self, root: u32) -> Result<Vec<Vec<Value>>, String> {
        let mut out = Vec::new();
        let mut stack = vec![root];
        let mut visits = 0;
        while let Some(n) = stack.pop() {
            visits += 1;
            if visits > MAX_VISITS {
                return Err("the table's pages loop".into());
            }
            let page = self.page(n)?;
            let base = if n == 1 { 100 } else { 0 };
            let kind = *page.get(base).ok_or("short page")?;
            let cells = u16_at(page, base + 3)? as usize;
            let header = if kind == 0x05 { 12 } else { 8 };
            for i in 0..cells {
                let ptr = u16_at(page, base + header + i * 2)? as usize;
                match kind {
                    // Interior table page: a left child, then a rowid.
                    0x05 => stack.push(u32_at(page, ptr)?),
                    // Leaf table page: payload size, rowid, payload.
                    0x0d => {
                        let (size, a) = varint(page, ptr)?;
                        let (_, b) = varint(page, ptr + a)?;
                        let payload = self.payload(page, ptr + a + b, size as usize)?;
                        out.push(record(&payload)?);
                    }
                    _ => return Err(format!("page {n} is not a table page")),
                }
            }
            if kind == 0x05 {
                stack.push(u32_at(page, base + 8)?);
            }
        }
        Ok(out)
    }

    /// A cell's payload, gathered from its page and any overflow pages.
    fn payload(&self, page: &[u8], at: usize, size: usize) -> Result<Vec<u8>, String> {
        let u = self.usable;
        let max_local = u - 35;
        if size <= max_local {
            return page
                .get(at..at + size)
                .map(<[u8]>::to_vec)
                .ok_or_else(|| "cell runs off its page".into());
        }
        let min_local = (u - 12) * 32 / 255 - 23;
        let k = min_local + (size - min_local) % (u - 4);
        let local = if k <= max_local { k } else { min_local };
        let mut out = page
            .get(at..at + local)
            .ok_or("cell runs off its page")?
            .to_vec();
        let mut next = u32_at(page, at + local)?;
        let mut visits = 0;
        while out.len() < size {
            visits += 1;
            if next == 0 || visits > MAX_VISITS {
                return Err("overflow chain ends early".into());
            }
            let p = self.page(next)?;
            next = u32_at(p, 0)?;
            let take = (size - out.len()).min(u - 4);
            out.extend_from_slice(p.get(4..4 + take).ok_or("short overflow page")?);
        }
        Ok(out)
    }
}

/// Copies committed WAL frames over the database pages, newest last. Frames
/// from an older log generation carry other salts and are skipped, and frames
/// after the last commit are ignored.
fn apply_wal(pages: &mut HashMap<u32, Vec<u8>>, wal: &[u8], page_size: usize) {
    if wal.len() < 32 || !matches!(u32_be(&wal[..4]), 0x377f_0682 | 0x377f_0683) {
        return;
    }
    if u32_be(&wal[8..12]) as usize != page_size {
        return;
    }
    let salts = (&wal[16..20], &wal[20..24]);
    let mut pending: Vec<(u32, &[u8])> = Vec::new();
    let mut at = 32;
    while at + 24 + page_size <= wal.len() {
        let frame = &wal[at..at + 24];
        if (&frame[8..12], &frame[12..16]) != salts {
            break;
        }
        pending.push((u32_be(&frame[..4]), &wal[at + 24..at + 24 + page_size]));
        // A non-zero database size marks the frame that commits a transaction.
        if u32_be(&frame[4..8]) != 0 {
            for (n, data) in pending.drain(..) {
                pages.insert(n, data.to_vec());
            }
        }
        at += 24 + page_size;
    }
}

fn u32_be(b: &[u8]) -> u32 {
    u32::from_be_bytes([b[0], b[1], b[2], b[3]])
}

fn u16_at(b: &[u8], at: usize) -> Result<u16, String> {
    b.get(at..at + 2)
        .map(|s| u16::from_be_bytes([s[0], s[1]]))
        .ok_or_else(|| "short page".into())
}

fn u32_at(b: &[u8], at: usize) -> Result<u32, String> {
    b.get(at..at + 4)
        .map(u32_be)
        .ok_or_else(|| "short page".into())
}

/// SQLite's big-endian varint: up to 9 bytes, 7 bits each, the 9th all 8.
fn varint(b: &[u8], at: usize) -> Result<(u64, usize), String> {
    let mut v: u64 = 0;
    for i in 0..9 {
        let byte = *b.get(at + i).ok_or("varint runs off the page")?;
        if i == 8 {
            return Ok(((v << 8) | byte as u64, 9));
        }
        v = (v << 7) | (byte & 0x7f) as u64;
        if byte & 0x80 == 0 {
            return Ok((v, i + 1));
        }
    }
    unreachable!()
}

fn record(p: &[u8]) -> Result<Vec<Value>, String> {
    let (header_len, mut at) = varint(p, 0)?;
    let header_len = header_len as usize;
    let mut types = Vec::new();
    while at < header_len {
        let (t, n) = varint(p, at)?;
        types.push(t);
        at += n;
    }
    let mut body = header_len;
    let mut out = Vec::with_capacity(types.len());
    for t in types {
        let int = |len: usize, body: usize| -> Result<i64, String> {
            let s = p.get(body..body + len).ok_or("record runs short")?;
            let mut v: i64 = if s[0] & 0x80 != 0 { -1 } else { 0 };
            for &byte in s {
                v = (v << 8) | byte as i64;
            }
            Ok(v)
        };
        let (value, len) = match t {
            0 => (Value::Null, 0),
            1..=4 => (Value::Int(int(t as usize, body)?), t as usize),
            5 => (Value::Int(int(6, body)?), 6),
            6 | 7 => (Value::Int(int(8, body)?), 8),
            8 => (Value::Int(0), 0),
            9 => (Value::Int(1), 0),
            n if n >= 12 => {
                let len = ((n - 12) / 2) as usize;
                let bytes = p.get(body..body + len).ok_or("record runs short")?.to_vec();
                if n % 2 == 0 {
                    (Value::Blob(bytes), len)
                } else {
                    (Value::Text(bytes), len)
                }
            }
            _ => return Err("unknown column type".into()),
        };
        out.push(value);
        body += len;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn varints_follow_the_file_format() {
        assert_eq!(varint(&[0x05], 0).unwrap(), (5, 1));
        assert_eq!(varint(&[0x81, 0x00], 0).unwrap(), (128, 2));
        assert_eq!(varint(&[0xff; 9], 0).unwrap().1, 9);
        assert!(varint(&[0x81], 0).is_err());
    }

    #[test]
    fn rejects_other_files() {
        assert!(Db::open(b"not a database at all", None).is_err());
        let mut bytes = vec![0u8; 512];
        bytes[..16].copy_from_slice(b"SQLite format 3\0");
        bytes[16..18].copy_from_slice(&300u16.to_be_bytes());
        assert!(Db::open(&bytes, None).is_err());
    }
}
