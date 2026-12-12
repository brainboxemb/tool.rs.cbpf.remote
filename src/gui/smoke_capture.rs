//! Actual rendered root viewport evidence, only from deterministic GUI checks.
use eframe::egui;
use std::{io::{self,Write},path::{Path,PathBuf},sync::mpsc};

#[derive(Default)]
pub(super) struct Capture {
    pending:Option<(&'static str,mpsc::Receiver<Result<(),String>>)>,
}

impl Capture {
    pub(super) fn take(&mut self,ctx:&egui::Context,name:&'static str)->Result<bool,String>{
        let Some(root)=std::env::var_os("CBPF_GUI_EVIDENCE").map(PathBuf::from) else{return Ok(true);};
        if let Some((expected,rx))=&self.pending{
            if *expected!=name{return Err("Screenshot phase changed before completion".into());}
            match rx.try_recv(){
                Ok(result)=>{self.pending=None;return result.map(|_|true);}
                Err(mpsc::TryRecvError::Empty)=>return Ok(false),
                Err(mpsc::TryRecvError::Disconnected)=>return Err("Screenshot callback disconnected".into()),
            }
        }
        let path=root.join(format!("{name}.bmp"));
        std::fs::create_dir_all(&root).map_err(|e|e.to_string())?;
        let (tx,rx)=mpsc::channel();
        let wake=ctx.clone();
        ctx.request_screenshot(move|image|{
            let _=tx.send(write_bmp(&path,&image).map_err(|e|e.to_string()));
            wake.request_repaint();
        });
        self.pending=Some((name,rx));
        Ok(false)
    }
}

// Top-down 24-bit BMP from the actual Glow framebuffer; no added dependency.
fn write_bmp(path:&Path,image:&egui::ColorImage)->io::Result<()>{
    let [width,height]=image.size;
    if width==0||height==0||width>8192||height>8192||image.pixels.len()!=width*height{
        return Err(io::Error::new(io::ErrorKind::InvalidData,"Invalid screenshot dimensions"));
    }
    let stride=(width*3+3)&!3;
    let size=(stride*height) as u32;
    let mut out=io::BufWriter::new(std::fs::File::create(path)?);
    out.write_all(b"BM")?;
    out.write_all(&(54+size).to_le_bytes())?;
    out.write_all(&[0;4])?;
    out.write_all(&54u32.to_le_bytes())?;
    out.write_all(&40u32.to_le_bytes())?;
    out.write_all(&(width as i32).to_le_bytes())?;
    out.write_all(&(-(height as i32)).to_le_bytes())?;
    out.write_all(&1u16.to_le_bytes())?;
    out.write_all(&24u16.to_le_bytes())?;
    out.write_all(&0u32.to_le_bytes())?;
    out.write_all(&size.to_le_bytes())?;
    out.write_all(&[0;16])?;
    let mut row=vec![0;stride];
    for pixels in image.pixels.chunks_exact(width){
        for (i,pixel) in pixels.iter().enumerate(){
            row[3*i..3*i+3].copy_from_slice(&[pixel.b(),pixel.g(),pixel.r()]);
        }
        out.write_all(&row)?;
    }
    out.flush()
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn bitmap_has_correct_top_down_rows_and_padding(){
        let root=tempfile::tempdir().unwrap();
        let path=root.path().join("test.bmp");
        let image=egui::ColorImage::new([1,2],vec![egui::Color32::RED,egui::Color32::BLUE]);
        write_bmp(&path,&image).unwrap();
        let bytes=std::fs::read(path).unwrap();
        assert_eq!(&bytes[..2],b"BM");
        assert_eq!(u32::from_le_bytes(bytes[2..6].try_into().unwrap()),62);
        assert_eq!(i32::from_le_bytes(bytes[22..26].try_into().unwrap()),-2);
        assert_eq!(&bytes[54..],&[0,0,255,0,255,0,0,0]);
    }
}
