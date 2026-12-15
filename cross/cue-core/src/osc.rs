//! OSC 1.0 codec (no external crates). Types: i f s b T F N. Bundles are read-only.

#[derive(Debug, Clone, PartialEq)]
pub enum Arg {
    Int(i32),
    Float(f32),
    Str(String),
    Blob(Vec<u8>),
    True,
    False,
    Nil,
}

impl Arg {
    /// Numeric value of an int, float or boolean argument.
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Arg::Int(i) => Some(*i as f64),
            Arg::Float(f) => Some(*f as f64),
            Arg::True => Some(1.0),
            Arg::False => Some(0.0),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    pub addr: String,
    pub args: Vec<Arg>,
}

impl Message {
    pub fn new(addr: &str, args: Vec<Arg>) -> Message {
        Message { addr: addr.into(), args }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OscError {
    Truncated,
    BadAddress,
    MissingTypeTags,
    BadString,
    UnknownType(char),
    BadLength,
    NotAMessage,
    TooDeep,
}

fn pad4(n: usize) -> usize {
    (4 - n % 4) % 4
}

fn read_str(b: &[u8], pos: &mut usize) -> Result<String, OscError> {
    let rest = b.get(*pos..).ok_or(OscError::Truncated)?;
    let end = rest.iter().position(|&c| c == 0).ok_or(OscError::Truncated)?;
    let s = std::str::from_utf8(&rest[..end]).map_err(|_| OscError::BadString)?.to_string();
    let total = end + 1;
    let total = total + pad4(total);
    if rest.len() < total {
        return Err(OscError::Truncated);
    }
    *pos += total;
    Ok(s)
}

fn take<'a>(b: &'a [u8], pos: &mut usize, n: usize) -> Result<&'a [u8], OscError> {
    let end = pos.checked_add(n).ok_or(OscError::BadLength)?;
    let s = b.get(*pos..end).ok_or(OscError::Truncated)?;
    *pos = end;
    Ok(s)
}

/// Decode one message (not a bundle).
pub fn decode(b: &[u8]) -> Result<Message, OscError> {
    if b.starts_with(b"#bundle") {
        return Err(OscError::NotAMessage);
    }
    let mut pos = 0;
    let addr = read_str(b, &mut pos)?;
    if !addr.starts_with('/') {
        return Err(OscError::BadAddress);
    }
    if pos >= b.len() {
        return Err(OscError::MissingTypeTags);
    }
    let tags = read_str(b, &mut pos)?;
    let Some(tags) = tags.strip_prefix(',') else { return Err(OscError::MissingTypeTags) };
    let mut args = vec![];
    for t in tags.chars() {
        match t {
            'i' => args.push(Arg::Int(i32::from_be_bytes(take(b, &mut pos, 4)?.try_into().unwrap()))),
            'f' => args.push(Arg::Float(f32::from_be_bytes(take(b, &mut pos, 4)?.try_into().unwrap()))),
            's' => args.push(Arg::Str(read_str(b, &mut pos)?)),
            'b' => {
                let n = i32::from_be_bytes(take(b, &mut pos, 4)?.try_into().unwrap());
                if n < 0 {
                    return Err(OscError::BadLength);
                }
                let n = n as usize;
                let data = take(b, &mut pos, n)?.to_vec();
                take(b, &mut pos, pad4(n))?;
                args.push(Arg::Blob(data));
            }
            'T' => args.push(Arg::True),
            'F' => args.push(Arg::False),
            'N' => args.push(Arg::Nil),
            c => return Err(OscError::UnknownType(c)),
        }
    }
    Ok(Message { addr, args })
}

/// Decode a message or a bundle (inner messages are returned in order; nested bundles are read too).
pub fn decode_packet(b: &[u8]) -> Result<Vec<Message>, OscError> {
    let mut out = vec![];
    packet(b, 0, &mut out)?;
    Ok(out)
}

fn packet(b: &[u8], depth: usize, out: &mut Vec<Message>) -> Result<(), OscError> {
    if depth > 8 {
        return Err(OscError::TooDeep);
    }
    if !b.starts_with(b"#bundle\0") {
        out.push(decode(b)?);
        return Ok(());
    }
    let mut pos = 8 + 8; // tag + time tag
    if b.len() < pos {
        return Err(OscError::Truncated);
    }
    while pos < b.len() {
        let n = i32::from_be_bytes(take(b, &mut pos, 4)?.try_into().unwrap());
        if n < 0 {
            return Err(OscError::BadLength);
        }
        let el = take(b, &mut pos, n as usize)?;
        packet(el, depth + 1, out)?;
    }
    Ok(())
}

fn put_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(s.as_bytes());
    out.push(0);
    for _ in 0..pad4(s.len() + 1) {
        out.push(0);
    }
}

pub fn encode(m: &Message) -> Vec<u8> {
    let mut out = vec![];
    put_str(&mut out, &m.addr);
    let mut tags = String::from(",");
    for a in &m.args {
        tags.push(match a {
            Arg::Int(_) => 'i',
            Arg::Float(_) => 'f',
            Arg::Str(_) => 's',
            Arg::Blob(_) => 'b',
            Arg::True => 'T',
            Arg::False => 'F',
            Arg::Nil => 'N',
        });
    }
    put_str(&mut out, &tags);
    for a in &m.args {
        match a {
            Arg::Int(i) => out.extend_from_slice(&i.to_be_bytes()),
            Arg::Float(f) => out.extend_from_slice(&f.to_be_bytes()),
            Arg::Str(s) => put_str(&mut out, s),
            Arg::Blob(d) => {
                out.extend_from_slice(&(d.len() as i32).to_be_bytes());
                out.extend_from_slice(d);
                for _ in 0..pad4(d.len()) {
                    out.push(0);
                }
            }
            _ => {}
        }
    }
    out
}
