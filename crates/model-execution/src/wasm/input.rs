//! Encode captured filename and source as data, with independent byte limits.
const FILENAME_LIMIT:usize=4096;

pub(super) fn encode(filename:&str,source:&str)->Result<Vec<u8>,&'static str>{
    if filename.is_empty()||filename.len()>FILENAME_LIMIT||filename.contains('\0'){
        return Err("Invalid model filename size or encoding");
    }
    if source.is_empty()||source.len()>crate::MODEL_SOURCE_LIMIT||source.contains('\0'){
        return Err("Invalid source size or encoding");
    }
    let mut bytes=Vec::with_capacity(4+filename.len()+source.len());
    bytes.extend_from_slice(&(filename.len() as u32).to_le_bytes());
    bytes.extend_from_slice(filename.as_bytes());
    bytes.extend_from_slice(source.as_bytes());
    Ok(bytes)
}

#[cfg(test)]
#[path="../../../model-guest/src/input.rs"]
mod guest_input;

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn exact_private_input_boundary(){
        let filename="é".repeat(FILENAME_LIMIT/2);
        let source="x".repeat(crate::MODEL_SOURCE_LIMIT);
        let bytes=encode(&filename,&source).unwrap();
        assert_eq!(bytes.len(),guest_input::MAX_INPUT);
        assert_eq!(guest_input::decode(&bytes),Some((filename.as_str(),source.as_str())));
        for (filename,source) in [("", "x"),("a\0b","x"),("x",""),("x","a\0b"),
                                  (&format!("{filename}x"),"x"),("x",&format!("{source}x"))]{
            assert!(encode(filename,source).is_err());
        }
        let input=encode("model.py","model = None").unwrap();
        assert_eq!(&input[..4],&8u32.to_le_bytes());
        assert_eq!(guest_input::decode(&input),Some(("model.py","model = None")));
        for malformed in [vec![],vec![1,0,0],vec![0,0,0,0,b'x'],vec![2,0,0,0,b'x'],
                          vec![1,0,0,0,b'x'],vec![1,0,0,0,255,b'x'],
                          vec![1,0,0,0,b'x',255],vec![1,0,0,0,0,b'x'],
                          vec![1,0,0,0,b'x',0],vec![255,255,255,255,b'x'],
                          vec![0;guest_input::MAX_INPUT+1]]{
            assert!(guest_input::decode(&malformed).is_none());
        }
    }
}
