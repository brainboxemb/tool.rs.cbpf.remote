//! Exact, linear changed-range comparison for a complete source replacement.
//! This is deliberately not a minimal diff. No whitespace normalization,
//! allocation proportional to line count, or external diff dependency.

#[derive(Debug, PartialEq, Eq)]
pub(super) struct ChangedRange<'a> {
    pub prefix: &'a str,
    pub original: &'a str,
    pub replacement: &'a str,
    pub suffix: &'a str,
}

pub(super) fn lines(text: &str) -> usize {
    text.split_inclusive('\n').count()
}

fn last_line(text: &str) -> &str {
    let without_final_newline = text.strip_suffix('\n').unwrap_or(text);
    let start = without_final_newline.rfind('\n').map_or(0, |i| i + 1);
    &text[start..]
}

pub(super) fn changed_range<'a>(original: &'a str, replacement: &'a str) -> ChangedRange<'a> {
    let mut prefix = 0;
    for (a, b) in original.split_inclusive('\n').zip(replacement.split_inclusive('\n')) {
        if a != b { break; }
        prefix += a.len();
    }
    let mut old_end = original.len();
    let mut new_end = replacement.len();
    while old_end > prefix && new_end > prefix {
        let a = last_line(&original[prefix..old_end]);
        let b = last_line(&replacement[prefix..new_end]);
        if a != b { break; }
        old_end -= a.len();
        new_end -= b.len();
    }
    ChangedRange {
        prefix: &original[..prefix],
        original: &original[prefix..old_end],
        replacement: &replacement[prefix..new_end],
        suffix: &original[old_end..],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn verify<'a>(old: &'a str, new: &'a str, expected: (&str, &str, &str, &str)) {
        let range = changed_range(old, new);
        assert_eq!((range.prefix, range.original, range.replacement, range.suffix), expected);
        assert_eq!([range.prefix, range.original, range.suffix].concat(), old);
        assert_eq!([range.prefix, range.replacement, range.suffix].concat(), new);
    }

    #[test]
    fn exact_insert_delete_replace_and_unchanged() {
        verify("a\nc\n", "a\nb\nc\n", ("a\n", "", "b\n", "c\n"));
        verify("a\nb\nc\n", "a\nc\n", ("a\n", "b\n", "", "c\n"));
        verify("a\nx\nsame\ny\nz\n", "a\nX\nsame\nY\nz\n",
            ("a\n", "x\nsame\ny\n", "X\nsame\nY\n", "z\n"));
        verify("a\nlast", "a\nlast", ("a\nlast", "", "", ""));
        verify("", "new", ("", "", "new", ""));
        verify("old", "", ("", "old", "", ""));
        verify("", "", ("", "", "", ""));
    }

    #[test]
    fn preserves_unicode_crlf_empty_and_repeated_lines() {
        verify("a\r\né\r\n", "a\né\r\n", ("", "a\r\n", "a\n", "é\r\n"));
        verify("same\n\nsame\nlast", "same\nother\n\nsame\nlast",
            ("same\n", "", "other\n", "\nsame\nlast"));
        verify("last\n", "last", ("", "last\n", "last", ""));
        assert_eq!(lines(""), 0);
        assert_eq!(lines("a\n\nb"), 3);
        assert_eq!(lines("a\n"), 1);
    }

    #[test]
    fn many_empty_lines_do_not_require_a_diff_matrix() {
        let tail = "\n".repeat(32 * 1024);
        let old = format!("old\n{tail}");
        let new = format!("new\n{tail}");
        verify(&old, &new, ("", "old\n", "new\n", &tail));
    }
}
