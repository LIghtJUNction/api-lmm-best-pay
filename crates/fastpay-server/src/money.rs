//! Exact two-decimal money parsing and JSON compatibility.

use std::{fmt, str::FromStr};

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

/// A non-floating-point monetary amount stored as integer cents.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Money {
    cents: i64,
    signing_value: String,
}

impl Money {
    /// Builds money from cents.
    #[must_use]
    pub fn from_cents(cents: i64) -> Self {
        Self {
            cents,
            signing_value: format_cents(cents),
        }
    }

    /// Returns the integer-cent storage representation.
    #[must_use]
    pub const fn cents(&self) -> i64 {
        self.cents
    }

    /// Returns the decimal spelling preserved by the payment signature contract.
    #[must_use]
    pub fn signing_value(&self) -> &str {
        &self.signing_value
    }

    fn parse(value: &str) -> Result<Self, &'static str> {
        let trimmed = value.trim();
        if trimmed.is_empty() || trimmed.starts_with('-') {
            return Err("金额格式不正确");
        }

        let (whole, fractional) = trimmed.split_once('.').unwrap_or((trimmed, ""));
        if whole.is_empty()
            || !whole.bytes().all(|byte| byte.is_ascii_digit())
            || !fractional.bytes().all(|byte| byte.is_ascii_digit())
            || fractional.len() > 2
        {
            return Err("金额最多保留两位小数");
        }

        let whole_cents = whole
            .parse::<i64>()
            .map_err(|_| "金额超出允许范围")?
            .checked_mul(100)
            .ok_or("金额超出允许范围")?;
        let fractional_cents = match fractional.len() {
            0 => 0,
            1 => fractional.parse::<i64>().map_err(|_| "金额格式不正确")? * 10,
            2 => fractional.parse::<i64>().map_err(|_| "金额格式不正确")?,
            _ => return Err("金额最多保留两位小数"),
        };

        Ok(Self {
            cents: whole_cents
                .checked_add(fractional_cents)
                .ok_or("金额超出允许范围")?,
            signing_value: trimmed.to_owned(),
        })
    }
}

impl FromStr for Money {
    type Err = &'static str;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::parse(value)
    }
}

impl Serialize for Money {
    #[expect(
        clippy::cast_precision_loss,
        reason = "the legacy DECIMAL(10,2) range is exactly representable at cent precision"
    )]
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_f64(self.cents as f64 / 100.0)
    }
}

impl<'de> Deserialize<'de> for Money {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct MoneyVisitor;

        impl de::Visitor<'_> for MoneyVisitor {
            type Value = Money;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a non-negative amount with at most two decimal places")
            }

            fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                Money::parse(&value.to_string()).map_err(E::custom)
            }

            fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                Money::parse(&value.to_string()).map_err(E::custom)
            }

            fn visit_f64<E>(self, value: f64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                if !value.is_finite() {
                    return Err(E::custom("金额格式不正确"));
                }
                Money::parse(&value.to_string()).map_err(E::custom)
            }

            fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                Money::parse(value).map_err(E::custom)
            }
        }

        deserializer.deserialize_any(MoneyVisitor)
    }
}

fn format_cents(cents: i64) -> String {
    format!("{}.{:02}", cents / 100, cents.abs() % 100)
}

#[cfg(test)]
mod tests {
    use super::Money;

    #[test]
    fn deserialize_should_preserve_decimal_spelling_for_signature() {
        let money: Money = serde_json::from_str("\"12.30\"").unwrap_or_else(|error| {
            panic!("test fixture should parse: {error}");
        });

        assert_eq!(money.signing_value(), "12.30");
    }

    #[test]
    fn deserialize_should_reject_more_than_two_decimal_places() {
        let result = serde_json::from_str::<Money>("\"0.001\"");

        assert!(result.is_err());
    }
}
