//! The QR code of the join link, as a matrix of modules for the page to draw.
//!
//! The encoding is the `qrcode` crate's (error correction level M); this module only shapes its
//! result for JavaScript.

use qrcode::{Color, EcLevel, QrCode};
use serde::Serialize;
use tsify::{Ts, Tsify};
use wasm_bindgen::JsError;
use wasm_bindgen::prelude::wasm_bindgen;

/// A QR code: `modules` holds `width * width` modules row by row, `true` for a dark one. It has no
/// quiet zone; the page adds it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct QrMatrix {
    /// The modules on a side.
    pub width: u32,
    /// The modules, row by row.
    pub modules: Vec<bool>,
}

/// The code of `text`, or `None` if it does not fit in the largest code.
#[must_use]
pub fn qr_matrix(text: &str) -> Option<QrMatrix> {
    let code = QrCode::with_error_correction_level(text.as_bytes(), EcLevel::M).ok()?;
    Some(QrMatrix {
        width: u32::try_from(code.width()).ok()?,
        modules: code
            .to_colors()
            .into_iter()
            .map(|colour| colour == Color::Dark)
            .collect(),
    })
}

/// The code of `text` for the page.
///
/// # Errors
///
/// If the text is too long for any code, or the value does not convert.
#[wasm_bindgen(js_name = qrMatrix)]
pub fn qr_matrix_js(text: &str) -> Result<Ts<QrMatrix>, JsError> {
    let matrix =
        qr_matrix(text).ok_or_else(|| JsError::new("the text does not fit in a QR code"))?;
    Ok(matrix.into_ts()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn matrix(text: &str) -> QrMatrix {
        qr_matrix(text).expect("fits")
    }

    #[test]
    fn the_matrix_is_square_with_a_valid_size() {
        for len in [1, 20, 100, 300] {
            let m = matrix(&"x".repeat(len));
            let width = m.width as usize;
            assert_eq!(m.modules.len(), width * width);
            assert!(
                width >= 21 && (width - 21).is_multiple_of(4),
                "width {width}"
            );
        }
    }

    #[test]
    fn the_size_grows_with_the_input() {
        let small = matrix("a").width;
        let large = matrix(&"a".repeat(200)).width;
        assert_eq!(small, 21);
        assert!(large > small);
    }

    #[test]
    fn the_same_input_gives_the_same_matrix() {
        let link = "https://example.org/#join=abcdef0123456789";
        assert_eq!(matrix(link), matrix(link));
        assert_ne!(matrix(link), matrix("https://example.org/#join=other"));
    }

    #[test]
    fn the_finder_patterns_are_in_three_corners() {
        let m = matrix("hello");
        let w = m.width as usize;
        let dark = |row: usize, col: usize| m.modules[row * w + col];
        // The corner module of each finder pattern is dark; the fourth corner has none.
        assert!(dark(0, 0) && dark(0, w - 1) && dark(w - 1, 0));
        assert!(dark(3, 3) && dark(3, w - 4) && dark(w - 4, 3));
    }

    #[test]
    fn a_text_too_long_for_any_code_gives_none() {
        assert_eq!(qr_matrix(&"x".repeat(3000)), None);
    }
}
