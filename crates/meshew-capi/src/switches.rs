// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

#![forbid(unsafe_code)]

//! The switch-string check of the C interface, transliterated from
//! checkSwitches in vendor/tangle/tangle_c.cpp. Anything tangle does not
//! implement is refused rather than ignored: a caller who asked for a
//! Voronoi diagram must not quietly get a plain mesh. The refusal texts are
//! byte-stable compat surface (R14).

use crate::abi::TANGLE_ERR_OPTION;
use crate::convert::ApiError;

/// Checks the switch string and returns the part to hand to the shared option
/// parser (meshew::parse_options). Bytes in, bytes out: a non-UTF-8 switch
/// character is refused by its byte value, exactly as the C++ original sees
/// it.
pub fn check_switches(switches: &[u8]) -> Result<String, ApiError> {
    let mut out = String::new();
    let mut i = 0_usize;
    while i < switches.len() {
        let c = switches[i];
        i += 1;
        match c {
            b'-' | b' ' | b'\t' => {}
            b'p' | b'A' | b'e' | b'n' | b'Y' | b'j' | b'O' | b'R' => out.push(c as char),
            b'q' | b'a' => {
                out.push(c as char);
                number(&mut out, &mut i, c, switches)?;
                // Scientific notation: "q1e9" would silently mean quality
                // with edges, so refuse it while a digit directly precedes.
                if i < switches.len()
                    && (switches[i] == b'e' || switches[i] == b'E')
                    && i + 1 < switches.len()
                    && (switches[i + 1].is_ascii_digit()
                        || switches[i + 1] == b'-'
                        || switches[i + 1] == b'+')
                    && out.len() > 1
                    && out.as_bytes()[out.len() - 1].is_ascii_digit()
                {
                    return Err(ApiError::new(
                        TANGLE_ERR_OPTION,
                        format!(
                            "Error: switch '{}' takes a plain decimal number; scientific notation is not supported.\n",
                            c as char
                        ),
                    ));
                }
            }
            // Console, file and numbering switches: nothing to do for an
            // in-memory call, where every index starts at 0.
            b'z' | b'Q' | b'V' | b'B' | b'N' | b'E' | b'P' | b'I' | b'X' => {}
            b'C' => {
                return Err(ApiError::new(
                    TANGLE_ERR_OPTION,
                    "Error: switch 'C' is not accepted here. It means \"check the mesh\" in Triangle and \"clean the input\" on the tangle command line. To clean the input, set clean_tolerance in the input struct.\n",
                ));
            }
            c => {
                let what = match c {
                    b'r' => Some("refining an existing mesh"),
                    b'v' => Some("Voronoi output"),
                    b'c' => Some("enclosing the convex hull"),
                    b'D' => Some("conforming Delaunay output"),
                    b'S' => Some("a limit on added points"),
                    b'u' => Some("a user-defined size test"),
                    b'o' => Some("higher-order elements"),
                    b'i' | b'F' | b'l' => Some("choosing the triangulation algorithm"),
                    b's' => Some("forcing segments by splitting"),
                    b'w' => Some("weighted triangulation"),
                    b'g' | b'x' => Some("this file output"),
                    _ => None,
                };
                let mut message = format!("Error: switch '{}' is not supported", c as char);
                if let Some(what) = what {
                    message.push_str(&format!(" (tangle does not implement {what})"));
                }
                message.push_str(".\n");
                return Err(ApiError::new(TANGLE_ERR_OPTION, message));
            }
        }
    }
    Ok(out)
}

/// Scans the digits of a q/a value with at most one '.', at least one digit,
/// and appends them to the filtered string. A bare switch is fine.
fn number(out: &mut String, i: &mut usize, sw: u8, switches: &[u8]) -> Result<(), ApiError> {
    let start = *i;
    let mut dots = 0;
    let mut digits = 0;
    while *i < switches.len() && (switches[*i].is_ascii_digit() || switches[*i] == b'.') {
        if switches[*i] == b'.' {
            dots += 1;
        } else {
            digits += 1;
        }
        *i += 1;
    }
    if *i == start {
        return Ok(()); // bare switch: fine
    }
    if dots > 1 || digits == 0 {
        return Err(ApiError::new(
            TANGLE_ERR_OPTION,
            format!(
                "Error: switch '{}' is followed by '{}', which is not a number.\n",
                sw as char,
                String::from_utf8_lossy(&switches[start..*i])
            ),
        ));
    }
    out.push_str(&String::from_utf8_lossy(&switches[start..*i]));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refused(switches: &[u8]) -> (i32, String) {
        let error = check_switches(switches).unwrap_err();
        (error.code, error.text)
    }

    #[test]
    fn passes_known_switches_through() {
        assert_eq!(check_switches(b"-pzq30QVBNEPIX").unwrap(), "pq30");
        assert_eq!(check_switches(b"pq30a0.01enA").unwrap(), "pq30a0.01enA");
        assert_eq!(check_switches(b"").unwrap(), "");
        assert_eq!(check_switches(b" \t").unwrap(), "");
    }

    #[test]
    fn refuses_unsupported_switches_with_exact_texts() {
        assert_eq!(
            refused(b"pr"),
            (
                TANGLE_ERR_OPTION,
                "Error: switch 'r' is not supported (tangle does not implement refining an existing mesh).\n"
                    .to_string()
            )
        );
        assert_eq!(
            refused(b"pS5"),
            (
                TANGLE_ERR_OPTION,
                "Error: switch 'S' is not supported (tangle does not implement a limit on added points).\n"
                    .to_string()
            )
        );
        assert_eq!(
            refused(b"p?"),
            (
                TANGLE_ERR_OPTION,
                "Error: switch '?' is not supported.\n".to_string()
            )
        );
        assert_eq!(
            refused(b"pg"),
            (
                TANGLE_ERR_OPTION,
                "Error: switch 'g' is not supported (tangle does not implement this file output).\n"
                    .to_string()
            )
        );
    }

    #[test]
    fn refuses_c_and_bad_numbers_with_exact_texts() {
        assert_eq!(
            refused(b"pC").1,
            "Error: switch 'C' is not accepted here. It means \"check the mesh\" in Triangle and \"clean the input\" on the tangle command line. To clean the input, set clean_tolerance in the input struct.\n"
        );
        assert_eq!(
            refused(b"pq3.4.5").1,
            "Error: switch 'q' is followed by '3.4.5', which is not a number.\n"
        );
        assert_eq!(
            refused(b"pa1e9").1,
            "Error: switch 'a' takes a plain decimal number; scientific notation is not supported.\n"
        );
        assert_eq!(
            refused(b"pq.").1,
            "Error: switch 'q' is followed by '.', which is not a number.\n"
        );
    }

    #[test]
    fn scientific_notation_edge_cases() {
        // 'e' after a non-digit is the edges switch, not scientific notation.
        assert_eq!(check_switches(b"pq30e").unwrap(), "pq30e");
        // "q1e" without a following digit: edges, not a refusal.
        assert_eq!(check_switches(b"q1e").unwrap(), "q1e");
        // "a1e" fails the digit-before check: no refusal.
        assert_eq!(check_switches(b"a1e").unwrap(), "a1e");
        // "q1e5": digit before 'e', digit after: refused.
        assert!(check_switches(b"q1e5").is_err());
    }
}
