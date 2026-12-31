//! State machine chuẩn cho ActionItem: todo / in_progress / blocked / done.

pub fn is_valid_status(s: &str) -> bool {
    matches!(s, "todo" | "in_progress" | "blocked" | "done")
}

/// Quy tắc chuyển trạng thái:
/// - Giữ nguyên trạng thái: luôn hợp lệ.
/// - Từ todo / in_progress / blocked: chuyển được sang mọi trạng thái hợp lệ.
/// - Từ done: chỉ được giữ done hoặc mở lại (reopen) về in_progress.
pub fn can_transition(curr: &str, next: &str) -> bool {
    if !is_valid_status(curr) || !is_valid_status(next) {
        return false;
    }
    if curr == next {
        return true;
    }
    if curr == "done" {
        return next == "in_progress";
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_done_reopen_rule() {
        assert!(can_transition("todo", "done"));
        assert!(can_transition("in_progress", "blocked"));
        assert!(can_transition("done", "in_progress"));
        assert!(can_transition("done", "done"));
        assert!(!can_transition("done", "todo"));
        assert!(!can_transition("done", "blocked"));
        assert!(!can_transition("todo", "invalid"));
    }
}
