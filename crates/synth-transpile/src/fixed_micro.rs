// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Zero-float signed fixed-point decimal type (`Micro(pub i64)`, scale `1_000_000 == 1.0`).
//! Provides pure-integer `i128` arithmetic, trig, `isqrt`, formatting, and serde JSON number
//! parsing with half-up rounding and scientific notation support.

use alloc::string::{String, ToString};
use core::fmt;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

pub const MICRO_SCALE: i64 = 1_000_000;
const Q16_ONE: i128 = 65_536;
const NANO_SCALE: i128 = 1_000_000_000;
const NANO_PI: i128 = 3_141_592_654;
const NANO_TAU: i128 = 6_283_185_307;
const NANO_HALF_PI: i128 = 1_570_796_327;

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Micro(pub i64);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParseMicroError {
    Empty,
    InvalidSyntax,
    Overflow,
}

impl fmt::Display for ParseMicroError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("empty numeric value"),
            Self::InvalidSyntax => f.write_str("invalid decimal syntax"),
            Self::Overflow => f.write_str("decimal value overflows Micro range"),
        }
    }
}

impl Micro {
    pub const ZERO: Self = Self(0);
    pub const ONE: Self = Self(MICRO_SCALE);
    pub const HALF: Self = Self(500_000);
    pub const PI: Self = Self(3_141_593);
    pub const TAU: Self = Self(6_283_185);
    pub const FRAC_PI_2: Self = Self(1_570_796);
    pub const MIN: Self = Self(i64::MIN);
    pub const MAX: Self = Self(i64::MAX);

    #[inline]
    pub const fn from_int(v: i64) -> Self { Self(v.saturating_mul(MICRO_SCALE)) }

    #[inline]
    pub const fn from_micro(v: i64) -> Self { Self(v) }

    #[inline]
    pub const fn raw(self) -> i64 { self.0 }

    #[inline]
    pub const fn abs(self) -> Self { Self(self.0.saturating_abs()) }

    #[inline]
    pub const fn neg(self) -> Self { Self(self.0.saturating_neg()) }

    #[inline]
    pub const fn saturating_add(self, rhs: Self) -> Self { Self(self.0.saturating_add(rhs.0)) }

    #[inline]
    pub const fn saturating_sub(self, rhs: Self) -> Self { Self(self.0.saturating_sub(rhs.0)) }

    #[inline]
    pub const fn div_i64(self, d: i64) -> Self {
        if d == 0 { return Self::ZERO; }
        let num = self.0 as i128;
        let den = d as i128;
        let neg = (num < 0) ^ (den < 0);
        let (an, ad) = (num.unsigned_abs(), den.unsigned_abs());
        let q = (an + ad / 2) / ad;
        let signed = if neg { -(q as i128) } else { q as i128 };
        Self(clamp_i64(signed))
    }

    #[inline]
    pub const fn mul(self, rhs: Self) -> Self {
        let p = (self.0 as i128) * (rhs.0 as i128);
        Self(div_round_i128(p, MICRO_SCALE as i128))
    }

    #[inline]
    pub const fn div(self, rhs: Self) -> Self {
        if rhs.0 == 0 { return Self::ZERO; }
        let num = (self.0 as i128) * (MICRO_SCALE as i128);
        Self(div_round_i128(num, rhs.0 as i128))
    }

    #[inline]
    pub const fn to_q16(self) -> i64 {
        let r = div_round_i128_unclamped((self.0 as i128) * Q16_ONE, MICRO_SCALE as i128);
        let lim = 1_000_000 * Q16_ONE;
        if r > lim { lim as i64 } else if r < -lim { (-lim) as i64 } else { r as i64 }
    }

    #[inline]
    pub const fn to_mm_i32(self) -> i32 {
        let r = div_round_i128_unclamped(self.0 as i128, 1_000);
        if r > i32::MAX as i128 { i32::MAX } else if r < i32::MIN as i128 { i32::MIN } else { r as i32 }
    }

    #[inline]
    pub const fn to_bps_rounded(self) -> i64 {
        div_round_i128(self.0 as i128, 100)
    }

    #[inline]
    pub const fn to_int_rounded(self) -> i64 {
        div_round_i128(self.0 as i128, MICRO_SCALE as i128)
    }

    #[inline]
    pub const fn isqrt_i128(n: i128) -> i128 {
        if n <= 0 { return 0; }
        let v = n as u128;
        if v < 2 { return v as i128; }
        let mut bit = 1u128 << ((127 - v.leading_zeros()) & !1);
        let (mut rem, mut res) = (v, 0u128);
        while bit != 0 {
            if rem >= res + bit { rem -= res + bit; res = (res >> 1) + bit; } else { res >>= 1; }
            bit >>= 2;
        }
        res as i128
    }

    #[inline]
    pub const fn sqrt_micro(self) -> Self {
        if self.0 <= 0 { return Self::ZERO; }
        Self(Self::isqrt_i128((self.0 as i128) * (MICRO_SCALE as i128)) as i64)
    }

    #[inline]
    pub const fn sin_micro(self) -> Self {
        sin_nano_to_micro((self.0 as i128).saturating_mul(1_000))
    }

    #[inline]
    pub const fn cos_micro(self) -> Self {
        sin_nano_to_micro((self.0 as i128).saturating_mul(1_000).saturating_add(NANO_HALF_PI))
    }

    pub fn fmt_fixed(self, places: u32) -> String {
        let p = places.min(6);
        let mag = (self.0 as i128).unsigned_abs();
        let step = 10u128.pow(6 - p);
        let scaled = (mag + step / 2) / step;
        let div = 10u128.pow(p);
        let whole = scaled / div;
        let frac = scaled % div;
        let sign = if self.0 < 0 && scaled != 0 { "-" } else { "" };
        if p == 0 {
            alloc::format!("{sign}{whole}")
        } else {
            alloc::format!("{sign}{whole}.{frac:0width$}", width = p as usize)
        }
    }

    pub fn to_canonical_json_number(self) -> String {
        let mag = (self.0 as i128).unsigned_abs();
        let whole = mag / (MICRO_SCALE as u128);
        let frac = mag % (MICRO_SCALE as u128);
        let sign = if self.0 < 0 && mag != 0 { "-" } else { "" };
        if frac == 0 {
            alloc::format!("{sign}{whole}")
        } else {
            let mut frac_s = alloc::format!("{frac:06}");
            while frac_s.ends_with('0') { frac_s.pop(); }
            alloc::format!("{sign}{whole}.{frac_s}")
        }
    }
}

#[inline]
const fn clamp_i64(v: i128) -> i64 {
    if v > i64::MAX as i128 { i64::MAX } else if v < i64::MIN as i128 { i64::MIN } else { v as i64 }
}

#[inline]
const fn div_round_i128_unclamped(num: i128, den: i128) -> i128 {
    if den == 0 { return 0; }
    let neg = (num < 0) ^ (den < 0);
    let (an, ad) = (num.unsigned_abs(), den.unsigned_abs());
    let q = (an + ad / 2) / ad;
    if neg { -(q as i128) } else { q as i128 }
}

#[inline]
const fn div_round_i128(num: i128, den: i128) -> i64 {
    clamp_i64(div_round_i128_unclamped(num, den))
}

const fn sin_nano_to_micro(raw_nano: i128) -> Micro {
    let mut a = raw_nano % NANO_TAU;
    if a > NANO_PI { a -= NANO_TAU; } else if a < -NANO_PI { a += NANO_TAU; }
    if a > NANO_HALF_PI { a = NANO_PI - a; } else if a < -NANO_HALF_PI { a = -NANO_PI - a; }
    let a2 = (a * a) / NANO_SCALE;
    let (mut term, mut sum, mut k) = (a, a, 1i128);
    while k <= 10 {
        term = -(term * a2) / (NANO_SCALE * (2 * k) * (2 * k + 1));
        sum += term;
        k += 1;
    }
    let m = div_round_i128_unclamped(sum, 1_000);
    let lim = MICRO_SCALE as i128;
    Micro(if m > lim { MICRO_SCALE } else if m < -lim { -MICRO_SCALE } else { m as i64 })
}

impl fmt::Display for Micro {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mag = (self.0 as i128).unsigned_abs();
        let whole = mag / (MICRO_SCALE as u128);
        let frac = mag % (MICRO_SCALE as u128);
        if self.0 < 0 && mag != 0 { f.write_str("-")?; }
        write!(f, "{whole}.{frac:06}")
    }
}

/// Parses a decimal string (optional `+`/`-`, fractional part, `e`/`E` exponent) into
/// `Micro(i64)` in pure `i128` arithmetic with half-up rounding past 6 decimal digits.
pub fn parse_decimal_micro(input: &str) -> Result<Micro, ParseMicroError> {
    let s = input.trim();
    if s.is_empty() { return Err(ParseMicroError::Empty); }
    let bytes = s.as_bytes();
    let mut i = 0usize;
    let neg = match bytes[i] {
        b'-' => { i += 1; true }
        b'+' => { i += 1; false }
        _ => false,
    };
    if i >= bytes.len() { return Err(ParseMicroError::InvalidSyntax); }
    let (mut sig, mut sig_digits, mut total_digits) = (0u128, 0u32, 0u32);
    let (mut saw_dot, mut dropped_int, mut kept_frac) = (false, 0i64, 0i64);
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'e' || b == b'E' { break; }
        if b == b'.' {
            if saw_dot { return Err(ParseMicroError::InvalidSyntax); }
            saw_dot = true;
            i += 1;
            continue;
        }
        if !b.is_ascii_digit() { return Err(ParseMicroError::InvalidSyntax); }
        total_digits += 1;
        let d = b - b'0';
        if sig == 0 && d == 0 {
            if saw_dot { kept_frac += 1; }
        } else if sig_digits < 19 {
            sig = sig * 10 + d as u128;
            sig_digits += 1;
            if saw_dot { kept_frac += 1; }
        } else if !saw_dot {
            dropped_int += 1;
        }
        i += 1;
    }
    if total_digits == 0 { return Err(ParseMicroError::InvalidSyntax); }
    let mut exp: i64 = 0;
    if i < bytes.len() {
        i += 1;
        if i >= bytes.len() { return Err(ParseMicroError::InvalidSyntax); }
        let exp_neg = match bytes[i] {
            b'-' => { i += 1; true }
            b'+' => { i += 1; false }
            _ => false,
        };
        if i >= bytes.len() { return Err(ParseMicroError::InvalidSyntax); }
        let mut emag: i64 = 0;
        while i < bytes.len() {
            let b = bytes[i];
            if !b.is_ascii_digit() { return Err(ParseMicroError::InvalidSyntax); }
            emag = emag.saturating_mul(10).saturating_add((b - b'0') as i64).min(1_000_000);
            i += 1;
        }
        exp = if exp_neg { -emag } else { emag };
    }
    if sig == 0 { return Ok(Micro::ZERO); }
    let shift = exp.saturating_add(6).saturating_add(dropped_int).saturating_sub(kept_frac);
    let mag: u128 = if shift >= 0 {
        if shift > 20 { return Err(ParseMicroError::Overflow); }
        let mut v = sig;
        for _ in 0..shift { v = v.checked_mul(10).ok_or(ParseMicroError::Overflow)?; }
        v
    } else if shift < -20 {
        0
    } else {
        let div = 10u128.pow((-shift) as u32);
        (sig + div / 2) / div
    };
    let signed = if neg {
        if mag > (i64::MAX as u128) + 1 { return Err(ParseMicroError::Overflow); }
        if mag == (i64::MAX as u128) + 1 { i64::MIN } else { -(mag as i64) }
    } else {
        if mag > i64::MAX as u128 { return Err(ParseMicroError::Overflow); }
        mag as i64
    };
    Ok(Micro(signed))
}

impl Serialize for Micro {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let text = self.to_canonical_json_number();
        let num: serde_json::Number = text.parse().map_err(serde::ser::Error::custom)?;
        num.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Micro {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum MicroToken {
            Text(String),
            Signed(i64),
            Unsigned(u64),
            Number(serde_json::Number),
        }
        // Integers and exact decimal strings bypass float parsing completely; bare fractional JSON
        // numbers only fall back to `serde_json::Number` when workspace `arbitrary_precision` is off.
        match MicroToken::deserialize(deserializer)? {
            MicroToken::Text(s) => parse_decimal_micro(&s).map_err(serde::de::Error::custom),
            MicroToken::Signed(v) => v.checked_mul(MICRO_SCALE).map(Micro)
                .ok_or_else(|| serde::de::Error::custom(ParseMicroError::Overflow)),
            MicroToken::Unsigned(v) => i64::try_from(v).ok()
                .and_then(|n| n.checked_mul(MICRO_SCALE)).map(Micro)
                .ok_or_else(|| serde::de::Error::custom(ParseMicroError::Overflow)),
            MicroToken::Number(num) => {
                if let Some(v) = num.as_i64() {
                    return v.checked_mul(MICRO_SCALE).map(Micro)
                        .ok_or_else(|| serde::de::Error::custom(ParseMicroError::Overflow));
                }
                if let Some(v) = num.as_u64() {
                    return i64::try_from(v).ok().and_then(|n| n.checked_mul(MICRO_SCALE)).map(Micro)
                        .ok_or_else(|| serde::de::Error::custom(ParseMicroError::Overflow));
                }
                parse_decimal_micro(&num.to_string()).map_err(serde::de::Error::custom)
            }
        }
    }
}
