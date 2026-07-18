//! Public utility tools that require no API key.

use crate::client::VirtualSms;
use crate::error::Error;
use crate::types::NumberCheckResult;

impl VirtualSms {
    /// Carrier + line-type lookup for an arbitrary E.164 number
    /// (e.g. `"+447911123456"`). Public, no API key required.
    pub async fn check_number(&self, number: &str) -> Result<NumberCheckResult, Error> {
        self.get_typed("/tools/number-check", &[("number", number.to_string())])
            .await
    }
}
