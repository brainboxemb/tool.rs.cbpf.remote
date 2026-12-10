//! Presentation of bounded agent text. Only complete, explicitly marked
//! Python backtick fences are source candidates; no Markdown is executed.

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Section<'a> {
    Prose(&'a str),
    Code { language: &'a str, text: &'a str, complete: bool },
}

impl<'a> Section<'a> {
    pub(super) fn python(&self) -> Option<&'a str> {
        match self {
            Self::Code { language, text, complete: true }
                if language.eq_ignore_ascii_case("python") || language.eq_ignore_ascii_case("py") => Some(*text),
            _ => None,
        }
    }
}

/// Keep exact byte slices, including line endings and indentation within code.
/// Opening/closing delimiters must be on their own lines; a shorter delimiter
/// inside a longer fence is ordinary code. A malformed opener stays prose.
pub(super) fn sections(text: &str) -> Vec<Section<'_>> {
    let mut out = Vec::new();
    let mut offset = 0;
    let mut prose_start = 0;
    let mut opened: Option<(usize, usize, &str)> = None;
    for line in text.split_inclusive('\n') {
        let start = offset;
        offset += line.len();
        let body = line.trim_end_matches(['\r', '\n']);
        let trimmed = body.trim_start_matches(' ');
        if body.len() - trimmed.len() > 3 { continue; }
        let count = trimmed.bytes().take_while(|b| *b == b'`').count();
        if count < 3 { continue; }
        let info = trimmed[count..].trim();
        if let Some((code_start, length, language)) = opened {
            if count >= length && info.is_empty() {
                out.push(Section::Code { language, text: &text[code_start..start], complete: true });
                opened = None;
                prose_start = offset;
            }
        } else if !info.contains('`') {
            if prose_start < start { out.push(Section::Prose(&text[prose_start..start])); }
            opened = Some((offset, count, info));
        }
    }
    if let Some((code_start, _, language)) = opened {
        out.push(Section::Code { language, text: &text[code_start..], complete: false });
    } else if prose_start < text.len() {
        out.push(Section::Prose(&text[prose_start..]));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_complete_python_blocks_are_candidates() {
        let text = "intro\n```python\n# café\r\nmodel = Box(1,2,3)\r\n```\n```sh\nnot Python\n```\n```py\nsecond\n```\n```python\nunfinished";
        let parts = sections(text);
        assert_eq!(parts.iter().filter_map(Section::python).collect::<Vec<_>>(),
            vec!["# café\r\nmodel = Box(1,2,3)\r\n", "second\n"]);
        assert!(matches!(parts.last(), Some(Section::Code { complete: false, .. })));
    }
    #[test]
    fn delimiters_are_not_interpreted_inside_code_or_prose() {
        let text = "inline ```python\n    ```python\n````python\n```\nsource\n````\n";
        let parts = sections(text);
        assert_eq!(parts.iter().filter_map(Section::python).collect::<Vec<_>>(), vec!["```\nsource\n"]);
        assert_eq!(sections("```python extra\na\n```").iter().filter_map(Section::python).count(), 0);
        assert_eq!(sections("```python\na\n``` trailing").iter().filter_map(Section::python).count(), 0);
    }
}
