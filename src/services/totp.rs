use hmac::{Hmac, KeyInit, Mac};
use sha1::Sha1;

const BASE32: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

pub fn generate_secret() -> String {
    let mut bytes = [0u8; 20];
    if let Ok(mut file) = std::fs::File::open("/dev/urandom") {
        use std::io::Read;
        let _ = file.read_exact(&mut bytes);
    }
    base32_encode(&bytes)
}

pub fn base32_encode(data: &[u8]) -> String {
    let mut out = String::new();
    let mut buffer: u32 = 0;
    let mut bits = 0u32;

    for byte in data {
        buffer = (buffer << 8) | u32::from(*byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            let index = ((buffer >> bits) & 31) as usize;
            out.push(BASE32[index] as char);
        }
    }
    if bits > 0 {
        let index = ((buffer << (5 - bits)) & 31) as usize;
        out.push(BASE32[index] as char);
    }

    out
}

pub fn base32_decode(text: &str) -> Option<Vec<u8>> {
    let cleaned: String = text
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '=')
        .collect::<String>()
        .to_uppercase();

    let mut out = Vec::new();
    let mut buffer: u32 = 0;
    let mut bits = 0u32;

    for ch in cleaned.chars() {
        let value = BASE32.iter().position(|c| *c as char == ch)? as u32;
        buffer = (buffer << 5) | value;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push(((buffer >> bits) & 0xff) as u8);
        }
    }

    Some(out)
}

fn hotp(secret: &[u8], counter: u64, digits: usize) -> u32 {
    let mut mac = Hmac::<Sha1>::new_from_slice(secret).expect("hmac accepts any key length");
    mac.update(&counter.to_be_bytes());
    let result = mac.finalize().into_bytes();

    let offset = (result[19] & 0x0f) as usize;
    let code = ((u32::from(result[offset]) & 0x7f) << 24)
        | (u32::from(result[offset + 1]) << 16)
        | (u32::from(result[offset + 2]) << 8)
        | u32::from(result[offset + 3]);

    code % 10u32.pow(digits as u32)
}

pub fn totp_at(secret_base32: &str, timestamp_secs: u64, digits: usize) -> Option<String> {
    let secret = base32_decode(secret_base32)?;
    let counter = timestamp_secs / 30;
    let code = hotp(&secret, counter, digits);
    Some(format!("{code:0digits$}", digits = digits))
}

pub fn verify_code(secret_base32: &str, code: &str, timestamp_secs: u64) -> bool {
    let code = code.trim().replace(' ', "");
    if code.len() != 6 || !code.chars().all(|c| c.is_ascii_digit()) {
        return false;
    }
    let Some(secret) = base32_decode(secret_base32) else {
        return false;
    };

    let counter = timestamp_secs / 30;
    for delta in [0u64, 1] {
        // Satu langkah sebelum dan sesudah untuk toleransi jam.
        let candidates = [counter - delta.min(counter), counter + delta];
        for candidate in candidates {
            if format!("{:06}", hotp(&secret, candidate, 6)) == code {
                return true;
            }
        }
    }
    false
}

pub fn otpauth_uri(secret_base32: &str, account: &str, issuer: &str) -> String {
    format!(
        "otpauth://totp/{}:{}?secret={}&issuer={}",
        url_encode(issuer),
        url_encode(account),
        secret_base32,
        url_encode(issuer),
    )
}

pub fn qr_svg(data: &str) -> String {
    let Ok(code) = qrcode::QrCode::new(data.as_bytes()) else {
        return String::new();
    };
    let width = code.width();
    let cells = code.to_colors();
    let mut path = String::new();
    for y in 0..width {
        for x in 0..width {
            if matches!(cells[y * width + x], qrcode::Color::Dark) {
                path.push_str(&format!("M{} {}h1v1h-1z", x + 2, y + 2));
            }
        }
    }
    format!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 {0} {0}' width='220' height='220'><rect width='100%' height='100%' fill='#ffffff'/><path d='{path}' fill='#000000'/></svg>",
        width + 4
    )
}

fn url_encode(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(byte as char),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

pub fn now_timestamp() -> u64 {
    // Seconds since epoch from the framework clock so tests can freeze time.
    laravel::now().timestamp().as_second().max(0) as u64
}

#[cfg(test)]
mod tests {
    use super::{base32_decode, base32_encode, totp_at, verify_code};

    // RFC 6238 test secret "12345678901234567890" (ASCII), SHA-1 variant.
    const SECRET: &str = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";

    #[test]
    fn base32_round_trip() {
        assert_eq!(base32_encode(b"12345678901234567890"), SECRET);
        assert_eq!(base32_decode(SECRET).unwrap(), b"12345678901234567890");
    }

    #[test]
    fn rfc6238_vectors() {
        // T=59 -> 94287082 (8-digit); last 6 digits 287082.
        assert_eq!(totp_at(SECRET, 59, 8).unwrap(), "94287082");
        assert_eq!(totp_at(SECRET, 59, 6).unwrap(), "287082");
        // T=1111111109 -> 07081804 (8-digit, SHA-1).
        assert_eq!(totp_at(SECRET, 1_111_111_109, 8).unwrap(), "07081804");
    }

    #[test]
    fn verifies_with_skew_window() {
        assert!(verify_code(SECRET, "287082", 59));
        assert!(verify_code(SECRET, "081804", 1_111_111_109));
        assert!(!verify_code(SECRET, "000000", 59));
        assert!(!verify_code(SECRET, "28708", 59));
    }
}
