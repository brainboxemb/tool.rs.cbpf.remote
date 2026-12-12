//! The private one-shot input layout. A filename is data, never a file grant.
const SOURCE_LIMIT:usize=128*1024;
const FILENAME_LIMIT:usize=4096;
pub const MAX_INPUT:usize=4+FILENAME_LIMIT+SOURCE_LIMIT;

pub fn decode(bytes:&[u8])->Option<(&str,&str)>{
    if bytes.len()>MAX_INPUT{return None;}
    let length=u32::from_le_bytes(bytes.get(..4)?.try_into().ok()?) as usize;
    if length==0||length>FILENAME_LIMIT{return None;}
    let (filename,source)=bytes.get(4..)?.split_at_checked(length)?;
    if source.is_empty()||source.len()>SOURCE_LIMIT{return None;}
    let filename=std::str::from_utf8(filename).ok()?;
    let source=std::str::from_utf8(source).ok()?;
    if filename.contains('\0')||source.contains('\0'){return None;}
    Some((filename,source))
}
