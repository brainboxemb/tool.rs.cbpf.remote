//! Strict, bounded ACP JSON; use the shared decoded-key parser.
use super::Failure;
use serde_json::Value;
const MAX_FRAME:usize=65536;
const MAX_DEPTH:usize=24;

pub(crate) fn strict_json(bytes:&[u8])->Result<Value,Failure>{
    cbpf_remote_model_execution::parse_bounded_json(bytes,MAX_FRAME,MAX_DEPTH)
        .map_err(|_|Failure::Protocol)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_duplicates_and_invalid_json() {
        for raw in [
            br#"{"id":1,"id":2}"#.as_slice(),
            br#"{"id":1,"\u0069d":2}"#,
            br#"{"outer":{"a":1,"a":2}}"#,
            br#"{"a":1} {"b":2}"#,
            b"",
        ] {
            assert_eq!(strict_json(raw), Err(Failure::Protocol));
        }
        assert_eq!(strict_json(br#"{"a":{"b":[1,2]}}"#).unwrap()["a"]["b"][1],2);
    }
    #[test]
    fn rejects_oversize_and_deep_json() {
        assert_eq!(strict_json(&vec![b' '; MAX_FRAME+1]),Err(Failure::Protocol));
        let deep=format!("{}0{}", "[".repeat(MAX_DEPTH+1),"]".repeat(MAX_DEPTH+1));
        assert_eq!(strict_json(deep.as_bytes()),Err(Failure::Protocol));
    }
}
