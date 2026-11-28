//! TimetableConnect v1 framing and the authenticated Xiaomi transport envelope.

pub const NAMESPACE: &[u8] = b"TimetableConnect";
pub const PB_TYPE: u32 = 0;
pub const HEADER: usize = 16;
pub const MAX_PAYLOAD: usize = 2304;
pub const DEFAULT_CHUNK: usize = 2048;
pub const WINDOW: usize = 8;
pub const OP_HELLO:u8=0x01; pub const OP_OPEN_READ:u8=0x10; pub const OP_READ:u8=0x11; pub const OP_CLOSE_READ:u8=0x12;
pub const OP_OPEN_WRITE:u8=0x20; pub const OP_WRITE:u8=0x21; pub const OP_COMMIT:u8=0x22; pub const OP_ABORT:u8=0x23;
pub const OP_PING:u8=0x30; pub const OP_GET_ACCESS:u8=0x42; pub const OP_DISCONNECT:u8=0x43;
pub const ST_OK:u8=0; pub const ST_CRC:u8=10;

pub fn put_u16(o:&mut Vec<u8>,v:u16){o.extend_from_slice(&v.to_le_bytes())} pub fn put_u32(o:&mut Vec<u8>,v:u32){o.extend_from_slice(&v.to_le_bytes())}
pub fn get_u16(d:&[u8],i:usize)->Option<u16>{Some(u16::from_le_bytes([*d.get(i)?,*d.get(i+1)?]))} pub fn get_u32(d:&[u8],i:usize)->Option<u32>{Some(u32::from_le_bytes([*d.get(i)?,*d.get(i+1)?,*d.get(i+2)?,*d.get(i+3)?]))}
pub fn crc32(data:&[u8],mut c:u32)->u32{for b in data{c^=*b as u32;for _ in 0..8{c=if c&1!=0{(c>>1)^0xedb88320}else{c>>1};}}c}
pub fn frame(flags:u8,op:u8,status:u8,req:u16,payload:&[u8])->Vec<u8>{assert!(payload.len()<=MAX_PAYLOAD);let mut o=Vec::with_capacity(HEADER+payload.len());o.extend_from_slice(b"CCN1");o.extend_from_slice(&[1,flags,op,status]);put_u16(&mut o,req);put_u16(&mut o,payload.len() as u16);put_u32(&mut o,0);o.extend_from_slice(payload);let crc=crc32(&o[HEADER..],crc32(&o[..12],0xffff_ffff))^0xffff_ffff;o[12..16].copy_from_slice(&crc.to_le_bytes());o}
pub fn request(op:u8,req:u16,payload:&[u8])->Vec<u8>{frame(0,op,0,req,payload)}
pub struct Response<'a>{pub flags:u8,pub op:u8,pub status:u8,pub req:u16,pub payload:&'a[u8]}
pub fn parse(d:&[u8])->Option<Response<'_>>{if d.len()<HEADER||&d[..4]!=b"CCN1"||d[4]!=1||d[5]>2||d.len()!=HEADER+get_u16(d,10)? as usize||get_u32(d,12)?!=(crc32(&d[HEADER..],crc32(&d[..12],0xffff_ffff))^0xffff_ffff){return None}Some(Response{flags:d[5],op:d[6],status:d[7],req:get_u16(d,8)?,payload:&d[HEADER..]})}
fn varint(o:&mut Vec<u8>,mut n:u32){while n>=128{o.push((n as u8&127)|128);n>>=7;}o.push(n as u8)} fn bytes(o:&mut Vec<u8>,f:u32,v:&[u8]){varint(o,(f<<3)|2);varint(o,v.len() as u32);o.extend_from_slice(v)}
pub fn wrap(frame:&[u8],id:u32)->Vec<u8>{let mut basic=Vec::new();bytes(&mut basic,1,NAMESPACE);bytes(&mut basic,2,&[]);let mut msg=Vec::new();bytes(&mut msg,1,&basic);bytes(&mut msg,2,frame);let mut app=Vec::new();bytes(&mut app,9,&msg);let mut out=Vec::new();varint(&mut out,8);varint(&mut out,PB_TYPE);varint(&mut out,16);varint(&mut out,id);bytes(&mut out,22,&app);out}
fn read_var(d:&[u8],at:&mut usize)->Option<u32>{let mut v=0;for sh in (0..35).step_by(7){let b=*d.get(*at)?;*at+=1;if sh==28&&b&0xf0!=0{return None}v|=((b&127)as u32)<<sh;if b&128==0{return Some(v)}}None}
fn field<'a>(d:&'a[u8],want:u32,wire:u32)->Option<&'a[u8]>{let mut at=0;let mut got=None;while at<d.len(){let tag=read_var(d,&mut at)?;let data=match tag&7{0=>{read_var(d,&mut at)?;&d[0..0]},2=>{let n=read_var(d,&mut at)? as usize;let e=at.checked_add(n)?;let x=d.get(at..e)?;at=e;x},1|5=>{let n=if tag&7==1{8}else{4};at=at.checked_add(n)?;d.get(at-n..at)?},_=>return None};if tag>>3==want{if (tag&7)!=wire||got.is_some(){return None}got=Some(data)}}got}
pub fn unwrap(d:&[u8])->Option<(Vec<u8>,u32)> {
    let mut at=0; let mut id=None; let mut typ=None;
    while at<d.len() {
        let tag=read_var(d,&mut at)?;
        match (tag>>3,tag&7) {
            (1,0)=>typ=Some(read_var(d,&mut at)?),
            (2,0)=>id=Some(read_var(d,&mut at)?),
            (22,2)=>{
                let n=read_var(d,&mut at)? as usize; let e=at.checked_add(n)?; let app=d.get(at..e)?; at=e;
                let msg=field(app,9,2)?; let basic=field(msg,1,2)?;
                if field(basic,1,2)? != NAMESPACE { return None; }
                let f=field(msg,2,2)?; let r=parse(f)?; let packet_id=id?;
                if typ != Some(PB_TYPE) || r.req as u32 != packet_id&0xffff { return None; }
                return Some((f.to_vec(),packet_id));
            }
            (_,0)=>{ let _=read_var(d,&mut at)?; }
            (_,2)=>{ let n=read_var(d,&mut at)? as usize; at=at.checked_add(n)?; }
            (_,1)=>at=at.checked_add(8)?,
            (_,5)=>at=at.checked_add(4)?,
            _=>return None,
        }
    }
    None
}

pub fn path(s:&str)->Vec<u8>{let mut o=Vec::new();put_u16(&mut o,s.len().min(u16::MAX as usize) as u16);o.extend_from_slice(s.as_bytes());o}
pub fn status_text(s:u8)->&'static str{match s{0=>"成功",1=>"参数错误",2=>"文件不存在",3=>"无权限或未连接",4=>"已存在",5=>"不是目录",6=>"是目录",7=>"空间不足",8=>"设备忙",9=>"IO失败",10=>"校验失败",11=>"传输顺序错误",12=>"不支持",13=>"文件过大",_=>"设备错误"}}

#[cfg(test)]mod tests{use super::*;#[test]fn ccn_roundtrip(){let f=request(OP_HELLO,7,&[]);let x=unwrap(&wrap(&f,0x12340007)).unwrap();let r=parse(&x.0).unwrap();assert_eq!((r.op,r.req,r.flags),(OP_HELLO,7,0));}#[test]fn wrong_crc_rejected(){let mut f=request(1,1,&[]);*f.last_mut().unwrap()^=1;assert!(parse(&f).is_none());}}
