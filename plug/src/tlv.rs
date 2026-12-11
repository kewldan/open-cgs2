//! Matter's TLV encoding: a control byte (tag form in the top 3 bits, element type in the low 5),
//! the tag, then the value, all little-endian. Only anonymous and context tags are written; any
//! tag form is read.

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tag {
    Anon,
    Ctx(u8),
    Other(u64),
}

#[derive(Debug, Clone, PartialEq)]
pub enum V {
    U(u64),
    I(i64),
    Bool(bool),
    F(f64),
    Str(String),
    Bytes(Vec<u8>),
    Null,
    Struct(Vec<(Tag, V)>),
    Array(Vec<(Tag, V)>),
    List(Vec<(Tag, V)>),
}

impl V {
    /// The member with context tag `tag` of a structure or list.
    pub fn get(&self, tag: u8) -> Option<&V> {
        self.items().iter().find(|(t, _)| *t == Tag::Ctx(tag)).map(|(_, v)| v)
    }
    pub fn items(&self) -> &[(Tag, V)] {
        match self {
            V::Struct(i) | V::Array(i) | V::List(i) => i,
            _ => &[],
        }
    }
    pub fn uint(&self) -> Option<u64> {
        match *self {
            V::U(u) => Some(u),
            V::I(i) if i >= 0 => Some(i as u64),
            _ => None,
        }
    }
    pub fn bytes(&self) -> Option<&[u8]> {
        match self {
            V::Bytes(b) => Some(b),
            _ => None,
        }
    }
    pub fn boolean(&self) -> Option<bool> {
        match *self {
            V::Bool(b) => Some(b),
            _ => None,
        }
    }
    pub fn text(&self) -> Option<&str> {
        match self {
            V::Str(s) => Some(s),
            _ => None,
        }
    }
    /// `get(tag)` as an unsigned number.
    pub fn u(&self, tag: u8) -> Option<u64> {
        self.get(tag).and_then(V::uint)
    }
    /// `get(tag)` as bytes.
    pub fn b(&self, tag: u8) -> Option<&[u8]> {
        self.get(tag).and_then(V::bytes)
    }
}

fn take<'a>(buf: &'a [u8], pos: &mut usize, n: usize) -> Result<&'a [u8], String> {
    let s = buf.get(*pos..*pos + n).ok_or("TLV ends early")?;
    *pos += n;
    Ok(s)
}

fn le(b: &[u8]) -> u64 {
    b.iter().rev().fold(0, |a, &x| a << 8 | x as u64)
}

/// One element at `pos`; `None` for the end of a container.
fn element(buf: &[u8], pos: &mut usize) -> Result<Option<(Tag, V)>, String> {
    let control = take(buf, pos, 1)?[0];
    let ty = control & 0x1F;
    let tag = match control >> 5 {
        0 => Tag::Anon,
        1 => Tag::Ctx(take(buf, pos, 1)?[0]),
        2 | 4 => Tag::Other(le(take(buf, pos, 2)?)),
        3 | 5 => Tag::Other(le(take(buf, pos, 4)?)),
        6 => Tag::Other(le(take(buf, pos, 6)?)),
        _ => Tag::Other(le(take(buf, pos, 8)?)),
    };
    let v = match ty {
        0x00..=0x03 => {
            let n = 1 << ty;
            let raw = le(take(buf, pos, n)?);
            let shift = 64 - 8 * n as u32;
            V::I(((raw << shift) as i64) >> shift)
        }
        0x04..=0x07 => V::U(le(take(buf, pos, 1 << (ty - 4))?)),
        0x08 => V::Bool(false),
        0x09 => V::Bool(true),
        0x0A => V::F(f32::from_bits(le(take(buf, pos, 4)?) as u32) as f64),
        0x0B => V::F(f64::from_bits(le(take(buf, pos, 8)?))),
        0x0C..=0x13 => {
            let n = le(take(buf, pos, 1 << ((ty - 0x0C) & 3))?) as usize;
            let data = take(buf, pos, n)?.to_vec();
            if ty < 0x10 {
                V::Str(String::from_utf8_lossy(&data).into_owned())
            } else {
                V::Bytes(data)
            }
        }
        0x14 => V::Null,
        0x15..=0x17 => {
            let mut items = Vec::new();
            while let Some(e) = element(buf, pos)? {
                items.push(e);
            }
            match ty {
                0x15 => V::Struct(items),
                0x16 => V::Array(items),
                _ => V::List(items),
            }
        }
        0x18 => return Ok(None),
        _ => return Err(format!("unknown TLV type {ty:#x}")),
    };
    Ok(Some((tag, v)))
}

/// The first element of `buf`.
pub fn decode(buf: &[u8]) -> Result<V, String> {
    let mut pos = 0;
    element(buf, &mut pos)?.map(|(_, v)| v).ok_or_else(|| "TLV starts with an end".into())
}

/// Writes TLV; containers take a closure that writes their members.
#[derive(Default)]
pub struct W(pub Vec<u8>);

impl W {
    pub fn new() -> Self {
        W(Vec::new())
    }
    fn head(&mut self, tag: Tag, ty: u8) {
        match tag {
            Tag::Anon => self.0.push(ty),
            Tag::Ctx(n) => self.0.extend_from_slice(&[0x20 | ty, n]),
            Tag::Other(_) => unreachable!("only anonymous and context tags are written"),
        }
    }
    pub fn u(&mut self, tag: Tag, v: u64) -> &mut Self {
        let (ty, n) = match v {
            0..=0xFF => (0x04, 1),
            0x100..=0xFFFF => (0x05, 2),
            0x1_0000..=0xFFFF_FFFF => (0x06, 4),
            _ => (0x07, 8),
        };
        self.head(tag, ty);
        self.0.extend_from_slice(&v.to_le_bytes()[..n]);
        self
    }
    pub fn boolean(&mut self, tag: Tag, v: bool) -> &mut Self {
        self.head(tag, if v { 0x09 } else { 0x08 });
        self
    }
    pub fn bytes(&mut self, tag: Tag, v: &[u8]) -> &mut Self {
        if v.len() < 256 {
            self.head(tag, 0x10);
            self.0.push(v.len() as u8);
        } else {
            self.head(tag, 0x11);
            self.0.extend_from_slice(&(v.len() as u16).to_le_bytes());
        }
        self.0.extend_from_slice(v);
        self
    }
    pub fn text(&mut self, tag: Tag, v: &str) -> &mut Self {
        self.head(tag, 0x0C);
        self.0.push(v.len() as u8);
        self.0.extend_from_slice(v.as_bytes());
        self
    }
    fn container(&mut self, tag: Tag, ty: u8, f: impl FnOnce(&mut W)) -> &mut Self {
        self.head(tag, ty);
        f(self);
        self.0.push(0x18);
        self
    }
    pub fn st(&mut self, tag: Tag, f: impl FnOnce(&mut W)) -> &mut Self {
        self.container(tag, 0x15, f)
    }
    pub fn array(&mut self, tag: Tag, f: impl FnOnce(&mut W)) -> &mut Self {
        self.container(tag, 0x16, f)
    }
    pub fn list(&mut self, tag: Tag, f: impl FnOnce(&mut W)) -> &mut Self {
        self.container(tag, 0x17, f)
    }
}

/// An anonymous structure written by `f`.
pub fn structure(f: impl FnOnce(&mut W)) -> Vec<u8> {
    let mut w = W::new();
    w.st(Tag::Anon, f);
    w.0
}

pub use Tag::Ctx as C;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        let b = structure(|w| {
            w.u(C(1), 5).u(C(2), 0x1234).bytes(C(3), &[1, 2, 3]).boolean(C(4), true);
            w.list(C(5), |w| {
                w.u(C(0), 1);
            });
            w.u(C(255), 12);
        });
        assert_eq!(&b[..5], &[0x15, 0x24, 0x01, 0x05, 0x25]);
        let v = decode(&b).unwrap();
        assert_eq!(v.u(1), Some(5));
        assert_eq!(v.u(2), Some(0x1234));
        assert_eq!(v.b(3), Some(&[1u8, 2, 3][..]));
        assert_eq!(v.get(4).and_then(V::boolean), Some(true));
        assert_eq!(v.get(5).unwrap().u(0), Some(1));
        assert_eq!(v.u(255), Some(12));
    }

    #[test]
    fn reads_signed_and_strings() {
        // -2 as int8 in context 1, "hi" in context 2.
        let v = decode(&[0x15, 0x20, 0x01, 0xFE, 0x2C, 0x02, 0x02, b'h', b'i', 0x18]).unwrap();
        assert_eq!(v.get(1), Some(&V::I(-2)));
        assert_eq!(v.get(2).and_then(V::text), Some("hi"));
    }
}
