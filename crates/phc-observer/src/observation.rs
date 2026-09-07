//! Source-specific observations, not a synchronization model or clock servo.

use crate::abi::MAX_SAMPLES;

/// One finite batch, constrained at the API boundary as well as at the CLI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SampleCount(u8);

impl SampleCount {
    pub fn new(value: u8) -> Result<Self, String> {
        if (1..=MAX_SAMPLES).contains(&value) {
            Ok(Self(value))
        } else {
            Err(format!("sample count must be between 1 and {MAX_SAMPLES}"))
        }
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

impl std::str::FromStr for SampleCount {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::new(
            value
                .parse()
                .map_err(|_| "sample count must be an integer from 1 to 25")?,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_count() {
        for n in 0..=u8::MAX {
            assert_eq!(SampleCount::new(n).is_ok(), (1..=25).contains(&n));
        }
        for bad in [
            "-1",
            "256",
            "NaN",
            "inf",
            "1.5",
            "0",
            "26",
            "999999999999999999",
        ] {
            assert!(bad.parse::<SampleCount>().is_err(), "{bad}");
        }
    }
}
