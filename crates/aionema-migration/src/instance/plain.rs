//! The pinned MessageSequence encoder stores plain text as an array of {type, data} maps.
//! All other MessagePack components stay opaque. No decoder allocates from declared lengths.
struct Cursor<'a>(&'a [u8]);
impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (part, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(part)
    }
    fn length(&mut self, first: u8, last: u8, wide: &[u8]) -> Option<usize> {
        let tag = self.take(1)?[0];
        if (first..=last).contains(&tag) {
            return Some((tag - first) as usize);
        }
        let width = match tag {
            0xd9 if wide.contains(&tag) => 1,
            0xda | 0xdc | 0xde if wide.contains(&tag) => 2,
            0xdb | 0xdd | 0xdf if wide.contains(&tag) => 4,
            _ => return None,
        };
        let mut bytes = [0; 4];
        bytes[4 - width..].copy_from_slice(self.take(width)?);
        Some(u32::from_be_bytes(bytes) as usize)
    }
    fn string(&mut self) -> Option<&'a str> {
        let n = self.length(0xa0, 0xbf, &[0xd9, 0xda, 0xdb])?;
        std::str::from_utf8(self.take(n)?).ok()
    }
}
pub(super) fn decode(bytes: &[u8]) -> Option<String> {
    let mut c = Cursor(bytes);
    let n = c.length(0x90, 0x9f, &[0xdc, 0xdd])?;
    if !(1..=1024).contains(&n) {
        return None;
    }
    let mut out = String::new();
    for _ in 0..n {
        if c.length(0x80, 0x8f, &[0xde, 0xdf])? != 2 {
            return None;
        }
        let mut label = None;
        let mut data = None;
        for _ in 0..2 {
            match c.string()? {
                "type" if label.is_none() => label = Some(c.string()?),
                "data" if data.is_none() => data = Some(c.string()?),
                _ => return None,
            }
        }
        if label != Some("text") {
            return None;
        }
        out.push_str(data?);
    }
    c.0.is_empty().then_some(out)
}
