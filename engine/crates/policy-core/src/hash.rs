/// FNV-1a de 64 bits. Se usa para claves de caché en Redis y para detectar
/// cambios de configuración en el cliente. No es criptográfico: en PostgreSQL
/// el checksum de integridad se calcula con `pgcrypto` (SHA-256).
pub fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

pub fn config_fingerprint(raw_json: &str) -> String {
    format!("{:016x}", fnv1a64(raw_json.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fingerprint_is_stable() {
        assert_eq!(config_fingerprint("{}"), config_fingerprint("{}"));
        assert_ne!(
            config_fingerprint("{\"a\":1}"),
            config_fingerprint("{\"a\":2}")
        );
    }
}
