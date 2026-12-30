use std::io::{BufRead, Read};

const LARGEST_HEAD: u64 = 16 * 1024;
const LARGEST_BODY: u64 = 64 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Malformed,
    TooLarge,
    Stranger,
    Unknown,
    Missing,
    Replaced,
}

impl Refusal {
    pub fn status(self) -> &'static str {
        match self {
            Self::Malformed => "400 Bad Request",
            Self::TooLarge => "413 Content Too Large",
            Self::Stranger => "403 Forbidden",
            Self::Unknown => "401 Unauthorized",
            Self::Missing => "404 Not Found",
            Self::Replaced => "409 Conflict",
        }
    }
}

#[derive(Debug)]
pub struct Request {
    pub method: String,
    pub path: String,
    pub body: Vec<u8>,
    headers: Vec<(String, String)>,
}

impl Request {
    pub fn read(connection: &mut impl BufRead) -> Result<Option<Self>, Refusal> {
        let mut head = connection.by_ref().take(LARGEST_HEAD);
        let Some(first) = line(&mut head)? else {
            return Ok(None);
        };
        let [method, path, "HTTP/1.1"] = first.split(' ').collect::<Vec<_>>()[..] else {
            return Err(Refusal::Malformed);
        };
        let (method, path) = (method.to_owned(), path.to_owned());
        let mut headers = Vec::new();
        loop {
            let header = line(&mut head)?.ok_or(Refusal::Malformed)?;
            if header.is_empty() {
                break;
            }
            let (name, value) = header.split_once(':').ok_or(Refusal::Malformed)?;
            headers.push((name.to_ascii_lowercase(), value.trim().to_owned()));
        }
        let mut request = Self {
            method,
            path,
            body: Vec::new(),
            headers,
        };
        request.body = request.read_body(connection)?;
        Ok(Some(request))
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        let mut found = self.headers.iter().filter(|(header, _)| header == name);
        match (found.next(), found.next()) {
            (Some((_, value)), None) => Some(value),
            _ => None,
        }
    }

    fn has(&self, name: &str) -> bool {
        self.headers.iter().any(|(header, _)| header == name)
    }

    fn read_body(&self, connection: &mut impl BufRead) -> Result<Vec<u8>, Refusal> {
        if self.has("transfer-encoding") {
            return Err(Refusal::Malformed);
        }
        if !self.has("content-length") {
            return Ok(Vec::new());
        }
        let length = self
            .header("content-length")
            .and_then(|length| length.parse::<u64>().ok())
            .ok_or(Refusal::Malformed)?;
        if length > LARGEST_BODY {
            return Err(Refusal::TooLarge);
        }
        let mut body = Vec::new();
        let read = connection
            .take(length)
            .read_to_end(&mut body)
            .map_err(|_| Refusal::Malformed)?;
        if read as u64 == length {
            Ok(body)
        } else {
            Err(Refusal::Malformed)
        }
    }
}

fn line(head: &mut impl BufRead) -> Result<Option<String>, Refusal> {
    let mut line = Vec::new();
    head.read_until(b'\n', &mut line)
        .map_err(|_| Refusal::Malformed)?;
    if line.is_empty() {
        return Ok(None);
    }
    let line = line.strip_suffix(b"\r\n").ok_or(Refusal::TooLarge)?;
    String::from_utf8(line.to_vec())
        .map(Some)
        .map_err(|_| Refusal::Malformed)
}
