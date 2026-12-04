//! Minimal, self-contained implementation of the `rustc-literal-escaper`
//! API surface required by `proc_macro`'s unstable `*_value` accessors.
//! Decodes Rust string/byte-string literal escape sequences.

#![no_std]

/// Opaque span identifier handed to the unescape callback.
pub type Span = u32;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EscapeError {
    InvalidEscape,
    InvalidUnicode,
    InvalidByte,
    UnexpectedEndOfInput,
}

impl EscapeError {
    pub fn is_fatal(&self) -> bool {
        true
    }
}

#[derive(Clone, Copy)]
pub struct Char(pub char);
impl Char {
    pub fn get(&self) -> char { self.0 }
}

#[derive(Clone, Copy)]
pub struct HighByte(pub u8);
impl HighByte {
    pub fn get(&self) -> u8 { self.0 }
}

#[derive(Clone, Copy)]
pub enum MixedUnit {
    Char(Char),
    HighByte(HighByte),
}

fn decode_hex(s: &str, width: usize) -> Option<u32> {
    let mut val: u32 = 0;
    if s.len() != width {
        return None;
    }
    for b in s.bytes() {
        val = val * 16 + match b {
            b'0'..=b'9' => b - b'0',
            b'a'..=b'f' => b - b'a' + 10,
            b'A'..=b'F' => b - b'A' + 10,
            _ => return None,
        } as u32;
    }
    Some(val)
}

fn read_escape(rest: &[u8], cb: &mut impl FnMut(Span, Result<char, EscapeError>)) -> Option<()> {
    match rest.first()? {
        b'n' => { cb(0, Ok('\n')); Some(()) }
        b't' => { cb(0, Ok('\t')); Some(()) }
        b'r' => { cb(0, Ok('\r')); Some(()) }
        b'0' => { cb(0, Ok('\0')); Some(()) }
        b'\\' => { cb(0, Ok('\\')); Some(()) }
        b'\'' => { cb(0, Ok('\'')); Some(()) }
        b'"' => { cb(0, Ok('"')); Some(()) }
        b'x' => {
            let hex = core::str::from_utf8(rest.get(1..3)?).ok()?;
            let v = decode_hex(hex, 2)? as u32;
            cb(0, Ok(char::from_u32(v).unwrap_or('\u{FFFD}')));
            Some(())
        }
        b'u' => {
            let body = &rest[2..];
            if let Some(end) = body.iter().position(|&c| c == b'}') {
                let hex = core::str::from_utf8(&body[..end]).ok()?;
                let v = decode_hex(hex, hex.len())?;
                match char::from_u32(v) {
                    Some(c) => { cb(0, Ok(c)); Some(()) }
                    None => { cb(0, Err(EscapeError::InvalidUnicode)); Some(()) }
                }
            } else {
                cb(0, Err(EscapeError::UnexpectedEndOfInput));
                None
            }
        }
        _ => { cb(0, Err(EscapeError::InvalidEscape)); Some(()) }
    }
}

/// Unescape a string literal, invoking `cb` for each decoded character.
pub fn unescape_str(s: &str, mut cb: impl FnMut(Span, Result<char, EscapeError>)) {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            if i + 1 < bytes.len() {
                if read_escape(&bytes[i + 1..], &mut cb).is_none() {
                    return;
                }
                // advance past the escape (computed by caller-side heuristics)
                let advance = match bytes[i + 1] {
                    b'x' => 4,
                    b'u' => {
                        let body = &bytes[i + 2..];
                        body.iter().position(|&c| c == b'}').map(|p| p + 3).unwrap_or(2)
                    }
                    _ => 2,
                };
                i += advance;
            } else {
                cb(i as Span, Err(EscapeError::UnexpectedEndOfInput));
                i += 1;
            }
        } else {
            let ch = s[i..].chars().next().unwrap_or('\u{FFFD}');
            cb(i as Span, Ok(ch));
            i += ch.len_utf8();
        }
    }
}

/// Unescape a C-string literal as a sequence of mixed units.
pub fn unescape_c_str(s: &str, mut cb: impl FnMut(Span, Result<MixedUnit, EscapeError>)) {
    unescape_str(s, |sp, res| match res {
        Ok(c) => {
            if c.is_ascii() {
                cb(sp, Ok(MixedUnit::HighByte(HighByte(c as u8))));
            } else {
                cb(sp, Ok(MixedUnit::Char(Char(c))));
            }
        }
        Err(e) => cb(sp, Err(e)),
    });
}

/// Unescape a byte-string literal as a sequence of bytes.
pub fn unescape_byte_str(s: &str, mut cb: impl FnMut(Span, Result<u8, EscapeError>)) {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            if i + 1 < bytes.len() {
                let mut got: Option<u32> = None;
                {
                    let mut cap = |sp: Span, r: Result<char, EscapeError>| {
                        if let Ok(c) = r {
                            got = Some(c as u32);
                        }
                    };
                    read_escape(&bytes[i + 1..], &mut cap);
                }
                match got {
                    Some(v) if v < 256 => {
                        cb(i as Span, Ok(v as u8));
                        let advance = match bytes[i + 1] {
                            b'x' => 4,
                            b'u' => {
                                let body = &bytes[i + 2..];
                                body.iter().position(|&c| c == b'}').map(|p| p + 3).unwrap_or(2)
                            }
                            _ => 2,
                        };
                        i += advance;
                    }
                    _ => { cb(i as Span, Err(EscapeError::InvalidByte)); i += 2; }
                }
            } else {
                cb(i as Span, Err(EscapeError::UnexpectedEndOfInput));
                i += 1;
            }
        } else {
            cb(i as Span, Ok(bytes[i]));
            i += 1;
        }
    }
}
