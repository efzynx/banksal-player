use qrcode::{Color, EcLevel, QrCode};
use serde::{Deserialize, Serialize};

/// Matriks modul QR siap dirender di Desktop (`RenderImage`) maupun Android (`Bitmap`).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct QrMatrix {
    pub width: u32,
    /// Baris-demi-baris: `'1'` untuk modul gelap, `'0'` untuk terang.
    pub modules: String,
}

/// Menghasilkan matriks QR (EC level M) dari payload EMVCo QRIS atau string serupa.
pub fn encode_qr_matrix(payload: &str) -> Result<QrMatrix, String> {
    let trimmed = payload.trim();
    if trimmed.is_empty() {
        return Err("Payload QR kosong.".into());
    }
    let code = QrCode::with_error_correction_level(trimmed.as_bytes(), EcLevel::M)
        .map_err(|e| format!("Gagal membuat kode QR: {e}"))?;
    let width = code.width() as u32;
    let mut modules = String::with_capacity((width * width) as usize);
    for color in code.into_colors() {
        modules.push(match color {
            Color::Dark => '1',
            Color::Light => '0',
        });
    }
    Ok(QrMatrix { width, modules })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_qris_payload_to_square_matrix() {
        let payload = "00020101021226590011ID.DANA.WWW011893600915301872454102090187245410303UMI51440014ID.CO.QRIS.WWW0215ID10200000000010303UMI5204541153033605405100015802ID5907FZNetid6013Kab. Situbondo6304ABCD";
        let m = encode_qr_matrix(payload).expect("qr should encode");
        assert!(m.width >= 21);
        assert_eq!(m.modules.len(), (m.width * m.width) as usize);
        assert!(m.modules.contains('1'));
        assert!(m.modules.contains('0'));
    }

    #[test]
    fn rejects_empty_payload() {
        assert!(encode_qr_matrix("   ").is_err());
    }
}
