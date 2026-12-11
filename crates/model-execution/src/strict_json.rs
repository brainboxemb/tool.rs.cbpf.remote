//! Strict bounded JSON shared by command transport and the Assistant.
// Adapted from Forge CAD Remote 6a236ac32bbc6cfce22b17c67fce7bf1191732b3 (MIT).
// See LICENSES/forge-cad-remote-MIT.txt.
use serde_json::Value;
use std::collections::BTreeSet;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidJson;

pub fn parse_bounded_json(bytes:&[u8],limit:usize,max_depth:usize)->Result<Value,InvalidJson>{
    if bytes.is_empty()||bytes.len()>limit{return Err(InvalidJson);}
    let value:Value=serde_json::from_slice(bytes).map_err(|_|InvalidJson)?;
    let mut scan=Scan{bytes,pos:0,max_depth};
    scan.value(0)?;
    scan.space();
    if scan.pos!=bytes.len(){return Err(InvalidJson);}
    Ok(value)
}

struct Scan<'a>{bytes:&'a [u8],pos:usize,max_depth:usize}
impl Scan<'_>{
    fn peek(&self)->Option<u8>{self.bytes.get(self.pos).copied()}
    fn space(&mut self){while matches!(self.peek(),Some(b' '|b'\t'|b'\n'|b'\r')){self.pos+=1;}}
    fn take(&mut self,b:u8)->Result<(),InvalidJson>{
        self.space();
        if self.peek()!=Some(b){return Err(InvalidJson);}
        self.pos+=1;Ok(())
    }
    fn quoted(&mut self)->Result<&[u8],InvalidJson>{
        self.space();
        let start=self.pos;
        self.take(b'"')?;
        loop{
            match self.peek().ok_or(InvalidJson)?{
                b'"'=>{self.pos+=1;return Ok(&self.bytes[start..self.pos]);}
                b'\\'=>{self.pos+=2;if self.pos>self.bytes.len(){return Err(InvalidJson);}}
                _=>self.pos+=1,
            }
        }
    }
    fn value(&mut self,depth:usize)->Result<(),InvalidJson>{
        if depth>self.max_depth{return Err(InvalidJson);}
        self.space();
        match self.peek(){
            Some(b'{')=>{
                self.pos+=1;self.space();
                let mut keys=BTreeSet::new();
                if self.peek()==Some(b'}'){self.pos+=1;return Ok(());}
                loop{
                    let key:String=serde_json::from_slice(self.quoted()?).map_err(|_|InvalidJson)?;
                    if !keys.insert(key){return Err(InvalidJson);}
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
                if self.pos==start{return Err(InvalidJson);}
            }
            None=>return Err(InvalidJson),
        }
        Ok(())
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strict_parser_bounds_and_decoded_duplicates(){
        for raw in [br#"{"x":1,"x":2}"#.as_slice(), br#"{"x":1,"\u0078":2}"#,
            br#"{"a":{"b":1,"b":2}}"#, br#"{"a":1} []"#, b""] {
            assert_eq!(parse_bounded_json(raw,128,4),Err(InvalidJson));
        }
        assert_eq!(parse_bounded_json(b"123",2,4),Err(InvalidJson));
        assert_eq!(parse_bounded_json(b"[[[0]]]",128,2),Err(InvalidJson));
        assert_eq!(parse_bounded_json(br#"{"a":[1,2]}"#,128,4).unwrap()["a"][1],2);
    }
}
