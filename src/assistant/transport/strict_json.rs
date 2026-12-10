//! Strict, bounded ACP JSON; reject duplicate decoded keys.
// Adapted from Forge CAD Remote 6a236ac32bbc6cfce22b17c67fce7bf1191732b3 (MIT).
// See LICENSES/forge-cad-remote-MIT.txt.
use super::Failure;
use serde_json::Value;
use std::collections::BTreeSet;
const MAX_FRAME:usize=65536;
const MAX_DEPTH:usize=24;

pub(crate) fn strict_json(bytes:&[u8])->Result<Value,Failure>{
    let limit=MAX_FRAME;
    let max_depth=MAX_DEPTH;
    if bytes.is_empty()||bytes.len()>limit{return Err(Failure::Protocol);}
    let value:Value=serde_json::from_slice(bytes).map_err(|_|Failure::Protocol)?;
    let mut scan=Scan{bytes,pos:0,max_depth};
    scan.value(0)?;
    scan.space();
    if scan.pos!=bytes.len(){return Err(Failure::Protocol);}
    Ok(value)
}

struct Scan<'a>{bytes:&'a [u8],pos:usize,max_depth:usize}
impl Scan<'_>{
    fn peek(&self)->Option<u8>{self.bytes.get(self.pos).copied()}
    fn space(&mut self){while matches!(self.peek(),Some(b' '|b'\t'|b'\n'|b'\r')){self.pos+=1;}}
    fn take(&mut self,b:u8)->Result<(),Failure>{
        self.space();
        if self.peek()!=Some(b){return Err(Failure::Protocol);}
        self.pos+=1;Ok(())
    }
    fn quoted(&mut self)->Result<&[u8],Failure>{
        self.space();
        let start=self.pos;
        self.take(b'"')?;
        loop{
            match self.peek().ok_or(Failure::Protocol)?{
                b'"'=>{self.pos+=1;return Ok(&self.bytes[start..self.pos]);}
                b'\\'=>{self.pos+=2;if self.pos>self.bytes.len(){return Err(Failure::Protocol);}}
                _=>self.pos+=1,
            }
        }
    }
    fn value(&mut self,depth:usize)->Result<(),Failure>{
        if depth>self.max_depth{return Err(Failure::Protocol);}
        self.space();
        match self.peek(){
            Some(b'{')=>{
                self.pos+=1;self.space();
                let mut keys=BTreeSet::new();
                if self.peek()==Some(b'}'){self.pos+=1;return Ok(());}
                loop{
                    let key:String=serde_json::from_slice(self.quoted()?).map_err(|_|Failure::Protocol)?;
                    if !keys.insert(key){return Err(Failure::Protocol);}
                    self.take(b':')?;
                    self.value(depth+1)?;
                    self.space();
                    if self.peek()==Some(b'}'){self.pos+=1;break;}
                    self.take(b',')?;
                }
            }
            Some(b'[')=>{
                self.pos+=1;self.space();
                if self.peek()==Some(b']'){self.pos+=1;return Ok(());}
                loop{
                    self.value(depth+1)?;self.space();
                    if self.peek()==Some(b']'){self.pos+=1;break;}
                    self.take(b',')?;
                }
            }
            Some(b'"')=>{self.quoted()?;}
            Some(_)=>{
                let start=self.pos;
                while matches!(self.peek(),Some(b) if !b" \t\r\n,]}".contains(&b)){self.pos+=1;}
                if self.pos==start{return Err(Failure::Protocol);}
            }
            None=>return Err(Failure::Protocol),
        }
        Ok(())
    }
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
