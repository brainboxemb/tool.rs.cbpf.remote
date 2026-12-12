//! Bounded local Open Recent list; no source content or execution authority.
use serde::{Deserialize,Serialize};
use std::{path::{Path,PathBuf},io::{Read,Write}};
const LIMIT:usize=20;
const MAX_BYTES:u64=512*1024;

#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="snake_case")]
pub(super) enum Kind { File, Folder, Project }
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Item { pub kind:Kind, pub path:PathBuf }
#[derive(Default,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Data { workspace:Vec<Item>, files:Vec<Item> }
#[derive(Default)]
pub(super) struct Recent { data:Data, storage:Option<PathBuf> }

fn location()->Option<PathBuf>{
    #[cfg(windows)]
    let root=std::env::var_os("LOCALAPPDATA").map(PathBuf::from).filter(|p|p.is_absolute())
        .map(|p|p.join("CBPF Remote"));
    #[cfg(not(windows))]
    let root=std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p|p.is_absolute())
        .or_else(||std::env::var_os("HOME").map(PathBuf::from).filter(|p|p.is_absolute()).map(|p|p.join(".config")))
        .map(|p|p.join("cbpf-remote"));
    root.map(|p|p.join("recent.json"))
}
impl Recent {
    pub fn local()->(Self,Option<String>){
        let Some(path)=location() else{return (Self::default(),Some("Recent history storage unavailable".into()));};
        Self::at(path)
    }
    pub fn at(path:PathBuf)->(Self,Option<String>){
        let loaded=(||->Result<Data,String>{
            let file=match std::fs::File::open(&path){
                Ok(f)=>f,Err(e) if e.kind()==std::io::ErrorKind::NotFound=>return Ok(Data::default()),
                Err(e)=>return Err(e.to_string()),
            };
            if !file.metadata().map_err(|e|e.to_string())?.is_file(){return Err("Not a regular history file".into());}
            let mut bytes=Vec::new();
            file.take(MAX_BYTES+1).read_to_end(&mut bytes).map_err(|e|e.to_string())?;
            if bytes.len() as u64>MAX_BYTES{return Err("History too large".into());}
            let data:Data=serde_json::from_slice(&bytes).map_err(|e|e.to_string())?;
            for (items,files) in [(&data.workspace,false),(&data.files,true)]{
                if items.len()>LIMIT{return Err("Too many recent items".into());}
                for (i,item) in items.iter().enumerate(){
                    if (item.kind==Kind::File)!=files||!item.path.is_absolute()
                        ||items[..i].contains(item){return Err("Invalid recent item".into());}
                }
            }
            Ok(data)
        })();
        let (data,warning)=match loaded{Ok(d)=>(d,None),Err(e)=>(Data::default(),Some(format!("Open Recent: {e}")))};
        (Self{data,storage:Some(path)},warning)
    }
    pub fn workspace(&self)->&[Item]{&self.data.workspace}
    pub fn files(&self)->&[Item]{&self.data.files}
    pub fn record(&mut self,kind:Kind,path:&Path)->Result<(),String>{
        let path=path.canonicalize().map_err(|e|e.to_string())?;
        let item=Item{kind,path};
        let group=if kind==Kind::File{&mut self.data.files}else{&mut self.data.workspace};
        if group.first()==Some(&item){return Ok(());}
        group.retain(|v|v!=&item);
        group.insert(0,item);
        group.truncate(LIMIT);
        self.save()
    }
    pub fn remove(&mut self,item:&Item)->Result<(),String>{
        self.data.workspace.retain(|v|v!=item);
        self.data.files.retain(|v|v!=item);
        self.save()
    }
    pub fn clear(&mut self)->Result<(),String>{self.data=Data::default();self.save()}
    fn save(&self)->Result<(),String>{
        let Some(path)=&self.storage else{return Ok(());};
        let parent=path.parent().ok_or("Missing history directory")?;
        std::fs::create_dir_all(parent).map_err(|e|e.to_string())?;
        let bytes=serde_json::to_vec(&self.data).map_err(|e|e.to_string())?;
        if bytes.len() as u64>MAX_BYTES{return Err("History too large".into());}
        let mut file=tempfile::NamedTempFile::new_in(parent).map_err(|e|e.to_string())?;
        file.write_all(&bytes).map_err(|e|e.to_string())?;
        file.as_file().sync_all().map_err(|e|e.to_string())?;
        file.persist(path).map_err(|e|e.to_string())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn bounded_order_dedup_reload_and_clear(){
        let dir=tempfile::tempdir().unwrap();
        let path=dir.path().join("recent.json");
        let (mut history,warn)=Recent::at(path.clone());
        assert!(warn.is_none());
        for i in 0..25{
            let file=dir.path().join(format!("{i}.py"));
            std::fs::write(&file,"").unwrap();
            history.record(Kind::File,&file).unwrap();
        }
        let file=dir.path().join("10.py");
        history.record(Kind::File,&file).unwrap();
        assert_eq!(history.files().len(),20);
        assert_eq!(history.files()[0].path,file.canonicalize().unwrap());
        history.record(Kind::Folder,dir.path()).unwrap();
        let project=dir.path().join("proj.yml");
        std::fs::write(&project,"").unwrap();
        history.record(Kind::Project,&project).unwrap();
        let (mut loaded,warn)=Recent::at(path.clone());
        assert!(warn.is_none());
        assert_eq!(loaded.files(),history.files());
        assert_eq!(loaded.workspace(),history.workspace());
        assert_eq!(loaded.workspace()[0].kind,Kind::Project);
        let missing=dir.path().join("missing.py");
        assert!(loaded.record(Kind::File,&missing).is_err());
        assert_eq!(loaded.files(),history.files());
        let item=loaded.files()[0].clone();
        loaded.remove(&item).unwrap();
        assert!(!Recent::at(path.clone()).0.files().contains(&item));
        loaded.clear().unwrap();
        let (empty,warn)=Recent::at(path);
        assert!(warn.is_none()&&empty.files().is_empty()&&empty.workspace().is_empty());
    }
    #[test]
    fn corrupt_history_is_nonfatal_and_not_implicitly_overwritten(){
        let dir=tempfile::tempdir().unwrap();
        let path=dir.path().join("recent.json");
        std::fs::write(&path,"bad").unwrap();
        let (history,warn)=Recent::at(path.clone());
        assert!(warn.is_some()&&history.files().is_empty());
        assert_eq!(std::fs::read_to_string(path).unwrap(),"bad");
    }
}
