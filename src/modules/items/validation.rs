pub(super) fn normalize(sku: &str, name: &str, qty: i32) -> Result<(String, String), &'static str> {
    let name = name.trim().to_owned();
    let sku = sku.trim().to_ascii_uppercase();
    if name.is_empty() || name.chars().count() > 100 || name.contains('\0') {
        return Err("Nama mesti antara 1 hingga 100 aksara.");
    }
    if sku.is_empty()
        || sku.len() > 32
        || !sku
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
    {
        return Err("SKU tidak sah.");
    }
    if qty < 0 {
        return Err("Kuantiti mesti sifar atau lebih.");
    }
    Ok((sku, name))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn trims_and_uppercases() {
        assert_eq!(
            normalize(" a-2_b ", " SSD ", 0).unwrap(),
            ("A-2_B".into(), "SSD".into())
        )
    }
    #[test]
    fn rejects_invalid_sku() {
        for s in ["", "foo bar", "ab/12", &"x".repeat(33)] {
            assert!(normalize(s, "SSD", 1).is_err())
        }
    }
    #[test]
    fn rejects_bad_fields() {
        assert!(normalize("X", " ", 1).is_err());
        assert!(normalize("X", "SSD", -1).is_err());
        assert!(normalize("X", &"a".repeat(101), 1).is_err())
    }
}
