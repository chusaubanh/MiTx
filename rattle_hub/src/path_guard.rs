//! Path-traversal guard: đảm bảo đường dẫn tương đối không thoát khỏi data/ hoặc Output/.

pub fn is_safe_relative_path(rel: &str) -> bool {
    let bytes = rel.as_bytes();
    if bytes.is_empty() || bytes.len() > 256 {
        return false;
    }
    if bytes[0] == b'/' || bytes[0] == b'\\' {
        return false;
    }
    if rel.contains('\0') || rel.contains('\\') || rel.contains(':') || rel.contains("..") {
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_traversal_and_absolute_paths() {
        assert!(is_safe_relative_path("2026-12-28_check-in.json"));
        assert!(is_safe_relative_path("Output/2026-12-28_check-in.txt"));
        assert!(!is_safe_relative_path(""));
        assert!(!is_safe_relative_path("../secret.txt"));
        assert!(!is_safe_relative_path("a/../b"));
        assert!(!is_safe_relative_path("/etc/passwd"));
        assert!(!is_safe_relative_path("C:\\Windows\\win.ini"));
    }
}
