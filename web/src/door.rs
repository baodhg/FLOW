use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::request::{Refusal, Request};

pub const SESSION_HEADER: &str = "x-flow-session";

struct Secrets {
    session: String,
    code: Option<String>,
}

pub struct Door {
    address: String,
    secrets: Mutex<Secrets>,
}

impl Door {
    pub fn new(address: String, session: String) -> Self {
        Self {
            address,
            secrets: Mutex::new(Secrets {
                session,
                code: None,
            }),
        }
    }

    pub fn expect(&self, code: String) {
        self.secrets().code = Some(code);
    }

    pub fn admit_host(&self, request: &Request) -> Result<(), Refusal> {
        allow(
            request.header("host") == Some(self.address.as_str()),
            Refusal::Stranger,
        )
    }

    pub fn admit_origin(&self, request: &Request) -> Result<(), Refusal> {
        let own = format!("http://{}", self.address);
        allow(
            request.header("origin") == Some(own.as_str()),
            Refusal::Stranger,
        )
    }

    pub fn admit_session(&self, request: &Request) -> Result<(), Refusal> {
        let given = request.header(SESSION_HEADER).unwrap_or_default();
        allow(same(given, &self.secrets().session), Refusal::Unknown)
    }

    pub fn redeem(&self, code: &[u8]) -> Result<String, Refusal> {
        let mut secrets = self.secrets();
        let is_expected = secrets
            .code
            .as_deref()
            .is_some_and(|expected| same(&String::from_utf8_lossy(code), expected));
        allow(is_expected, Refusal::Unknown)?;
        secrets.code = None;
        Ok(secrets.session.clone())
    }

    fn secrets(&self) -> MutexGuard<'_, Secrets> {
        self.secrets.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn allow(is_allowed: bool, refusal: Refusal) -> Result<(), Refusal> {
    is_allowed.then_some(()).ok_or(refusal)
}

fn same(given: &str, expected: &str) -> bool {
    let differences = given
        .bytes()
        .zip(expected.bytes())
        .fold(0, |found, (left, right)| found | (left ^ right));
    !expected.is_empty() && given.len() == expected.len() && differences == 0
}
