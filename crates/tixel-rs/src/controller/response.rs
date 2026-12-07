use alloc::vec::Vec;

use crate::error::Error;

#[derive(Debug, Clone)]
pub struct Response {
    pub(crate) results: Vec<Result<(), Error>>,
}

impl Response {
    pub fn check(&self) -> Result<(), Error> {
        self.results
            .iter()
            .find_map(|r| r.as_ref().err().cloned().map(Err))
            .unwrap_or(Ok(()))
    }

    #[must_use]
    pub fn results(&self) -> &[Result<(), Error>] {
        &self.results
    }
}
