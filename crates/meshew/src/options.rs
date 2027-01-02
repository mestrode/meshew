// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! The shared switch-string-to-Options mapping (issue #42).
//!
//! Transliterated from parseOptions in vendor/tangle/tangle.cpp, which
//! upstream main() and the C interface (tangle_c.cpp) share. The CLI boundary
//! (meshew-cli) and the compat boundary (meshew-capi) both call this function;
//! the C++ original lives in the core translation unit for the same reason.
//! The number conversion classifies the std::stod failure kinds instead of
//! terminating: the CLI boundary reproduces the C++ process abort, the compat
//! boundary maps them to TANGLE_ERR_INTERNAL, exactly as the C++ call sites
//! behave (terminate in main, caught in tangle_triangulate).

use meshew_io::console::{ConsoleSink, LineEvent};
use meshew_io::mesh::{MINANGLE_MAX_VAL, Options};
use meshew_io::strtod_impl::strtod;

/// The std::stod failure kinds the option parser can hit (libstdc++ throws
/// both with what() == "stod").
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OptionsNumberError {
    /// std::invalid_argument: the number could not be converted at all.
    InvalidArgument,
    /// std::out_of_range: the conversion overflowed or underflowed.
    OutOfRange,
}

/// Parses one switch number with the std::stod failure classification.
fn parse_switch_number(num: &str) -> Result<f64, OptionsNumberError> {
    match strtod(num.as_bytes()) {
        Some((value, consumed)) if value.is_finite() => {
            let nonzero = num.as_bytes()[..consumed]
                .iter()
                .any(|byte| matches!(byte, b'1'..=b'9'));
            if (value == 0.0 && nonzero) || (value != 0.0 && value.abs() < f64::MIN_POSITIVE) {
                Err(OptionsNumberError::OutOfRange)
            } else {
                Ok(value)
            }
        }
        Some(_) => Err(OptionsNumberError::OutOfRange),
        None => Err(OptionsNumberError::InvalidArgument),
    }
}

/// Parses a switch string into Options, transliterated from parseOptions in
/// vendor/tangle/tangle.cpp. Unknown switches are ignored, as upstream does;
/// the compat layer refuses them before calling this (checkSwitches in
/// vendor/tangle/tangle_c.cpp).
pub fn parse_options(
    switch_str: &str,
    sink: &mut dyn ConsoleSink,
) -> Result<Options, OptionsNumberError> {
    let mut opts = Options::default();
    let bytes = switch_str.as_bytes();
    let mut i = 0_usize;
    while i < bytes.len() {
        let c = bytes[i];
        i += 1;
        match c {
            b'p' => opts.pslg = true,
            b'P' => opts.no_poly_out = true,
            b'g' => opts.dump_poly = true,
            b'j' => opts.jettison = true,
            b'q' => {
                opts.quality = true;
                if i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                    let start = i;
                    while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                        i += 1;
                    }
                    let mut req = parse_switch_number(&switch_str[start..i])?;
                    if req > MINANGLE_MAX_VAL {
                        sink.emit(LineEvent::MinAngleClamped {
                            requested: req,
                            limit: MINANGLE_MAX_VAL,
                        });
                        req = MINANGLE_MAX_VAL;
                    }
                    opts.min_angle = req;
                }
            }
            b'e' => opts.edges = true,
            b'A' => opts.regions = true,
            b'a' => {
                opts.area_limit = true;
                if i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                    let start = i;
                    while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                        i += 1;
                    }
                    opts.max_area = parse_switch_number(&switch_str[start..i])?;
                }
            }
            b'z' => {
                opts.zero_indexed = true;
            }
            b'Q' => opts.quiet = true,
            b'I' => opts.suppress_iter = true,
            b'O' => opts.no_holes = true,
            b'Y' => opts.no_steiner = true,
            b'n' => opts.neighbors = true,
            b'x' => opts.stamp = true,
            b'R' => opts.reorder = true,
            b'C' => {
                opts.clean_pslg = true;
                if i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                    let start = i;
                    while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                        i += 1;
                    }
                    opts.clean_tol = parse_switch_number(&switch_str[start..i])?;
                }
            }
            _ => {}
        }
    }
    Ok(opts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use meshew_io::console::NullSink;

    #[test]
    fn parse_options_default_on_empty() {
        assert_eq!(
            parse_options("", &mut NullSink).unwrap(),
            Options::default()
        );
    }

    #[test]
    fn parse_options_fields() {
        let opts = parse_options("pq30eAn", &mut NullSink).unwrap();
        assert!(opts.pslg && opts.quality && opts.edges && opts.regions && opts.neighbors);
        assert_eq!(opts.min_angle, 30.0);
    }

    #[test]
    fn parse_options_number_errors() {
        // Overflow to infinity: std::stod throws out_of_range.
        let overflow = format!("q{}", "9".repeat(400));
        assert_eq!(
            parse_options(&overflow, &mut NullSink),
            Err(OptionsNumberError::OutOfRange)
        );
        // Underflow to zero with nonzero digits: out_of_range.
        let underflow = format!("q0.{}1", "0".repeat(400));
        assert_eq!(
            parse_options(&underflow, &mut NullSink),
            Err(OptionsNumberError::OutOfRange)
        );
    }
}
