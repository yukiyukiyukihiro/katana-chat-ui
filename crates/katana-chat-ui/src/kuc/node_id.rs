pub(super) fn control_index(id: &str) -> Option<usize> {
    index(id.strip_prefix("chat.composer.control.")?)
}

pub(super) fn history_index(id: &str) -> Option<usize> {
    let suffix = id.strip_prefix("chat.history.session.")?;
    index(suffix.split('.').next()?)
}

/* WHY: 数字以外や表現範囲外の ID は既存の項目に誤って対応付けない。 */
fn index(segment: &str) -> Option<usize> {
    let digits = segment.strip_prefix('+').unwrap_or(segment);
    if digits.is_empty() {
        return None;
    }
    digits.bytes().try_fold(0usize, |value, digit| {
        if !digit.is_ascii_digit() {
            return None;
        }
        const RADIX: usize = 10;
        value
            .checked_mul(RADIX)?
            .checked_add(usize::from(digit - b'0'))
    })
}

#[cfg(test)]
mod tests {
    use super::{control_index, history_index};

    #[test]
    fn controls_use_the_whole_id_and_history_accepts_a_child() {
        assert_eq!(control_index("chat.composer.control.+2"), Some(2));
        assert_eq!(history_index("chat.history.session.02.title"), Some(2));
        assert_eq!(control_index("chat.composer.control.2.option.0"), None);
        assert_eq!(history_index("chat.history.session..title"), None);
        assert_eq!(
            control_index(&format!("chat.composer.control.{}0", usize::MAX)),
            None
        );
        assert_eq!(
            history_index(&format!("chat.history.session.{}", usize::MAX)),
            Some(usize::MAX)
        );
    }
}
