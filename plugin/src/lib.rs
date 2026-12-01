use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use base64::Engine;
use serde_json::Value;

mod reminders; mod schedule; mod json_editor; mod model; mod page; mod protocol; mod state; mod view;

wit_bindgen::generate!({ path: "wit", world: "timetable-v4", generate_all });

use crate::astrobox::psys_host_v4::{clipboard, device, dialog, register, timer, transport, ui};
use crate::exports::astrobox::psys_plugin_v4::{event, lifecycle};
use crate::exports::astrobox::psys_plugin_v4::event::EventType;
use model::Course;

static PREFIX: AtomicU32 = AtomicU32::new(0);
static TIMER: Mutex<Option<u64>> = Mutex::new(None);
const PATH: &str = "/data/timetable/courses.json";

struct TimetablePlugin;

fn render(){let s=state::snapshot();if let Some(root)=&s.root{ui::render(root,page::build(&s).into_element());}}
fn next_req()->u16{state::with(|s|{let r=s.next_req;s.next_req=s.next_req.wrapping_add(1).max(1);r})}
fn event_value(p:&str)->String{serde_json::from_str::<Value>(p).ok().and_then(|v|v.get("value").or_else(||v.get("target").and_then(|x|x.get("value"))).unwrap_or(&v).as_str().map(str::to_owned)).unwrap_or_default()}
fn timer_payload(p:&str)->String{serde_json::from_str::<Value>(p).ok().and_then(|v|v.get("payload").and_then(Value::as_str).map(str::to_owned)).unwrap_or_else(||p.to_owned())}

async fn send(op:u8,req:u16,payload:&[u8])->Result<(),String>{let addr=state::with(|s|s.selected_addr.clone());if addr.is_empty(){return Err("没有选择设备".into())}let id=PREFIX.load(Ordering::SeqCst)|req as u32;transport::send(addr,protocol::wrap(&protocol::request(op,req,payload),id)).await.map_err(|e|e.to_string())}
async fn request(op:u8,payload:&[u8])->Result<u16,String>{if state::with(|s|s.pending.is_some()){return Err("设备仍在处理上一条请求".into())}let req=next_req();state::with(|s|s.pending=Some((op,req)));send(op,req,payload).await.map(|_|req).map_err(|e|{state::with(|s|s.pending=None);e})}

async fn refresh_devices(){let ds=device::get_connected_device_list().await;state::with(|s|{s.devices=ds.into_iter().map(|d|state::Device{name:d.name,addr:d.addr}).collect();if s.selected_addr.is_empty(){s.selected_addr=s.devices.first().map(|d|d.addr.clone()).unwrap_or_default();}});render();}
async fn connect(){let addr=state::with(|s|s.selected_addr.clone());if addr.is_empty(){state::status("请先刷新并选择设备",true);render();return}let now=SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().subsec_nanos();let prefix=((now.rotate_left(9)&0xffff_0000)|0x10000) & 0xffff_0000;PREFIX.store(prefix,Ordering::SeqCst);state::with(|s|{s.busy=true;s.connected=false;s.error=false;s.status="正在连接模块…".into();});render();if let Err(e)=register::register_transport_recv(addr,register::TransportRecvFiler{xiaomi_vela_v5_channel_id:1,xiaomi_vela_v5_protobuf_typeid:protocol::PB_TYPE}).await{state::status(format!("注册设备传输失败：{e}"),true);state::with(|s|s.busy=false);render();return}let _=request(protocol::OP_HELLO,&[]).await;let mut t=TIMER.lock().unwrap_or_else(|e|e.into_inner());if t.is_none(){*t=Some(timer::set_interval(3000,"heartbeat"));}}

fn parse_hello(p:&[u8])->Option<usize>{if p.len()!=11||p[0]!=1{return None}let chunk=protocol::get_u16(p,1)? as usize;Some(chunk.clamp(256,protocol::DEFAULT_CHUNK))}
async fn heartbeat(){if !state::with(|s|s.connected && !s.busy && s.pending.is_none()){return}let _=request(protocol::OP_PING,&[]).await;}
async fn import_text(text: String) {
    let current = state::with(|s|s.table.clone());
    let report = match json_editor::prepare_import(&text, &current) {
        Ok(report) => report,
        Err(e) => { state::status(e,true); render(); return; }
    };
    let summary = format!("将导入 {} 门课程、{} 周。{}", report.table.courses.len(), report.table.total_weeks, report.warnings.join("；"));
    let answer = dialog::show_dialog(dialog::DialogType::Alert, dialog::DialogStyle::Website, dialog::DialogInfo {
        title: "确认导入课程表".into(), content: summary,
        buttons: vec![dialog::DialogButton{id:"cancel".into(), primary:false, content:"取消".into()}, dialog::DialogButton{id:"apply".into(), primary:true, content:"导入".into()}],
    }).await;
    if answer.clicked_btn_id != "apply" { return; }
    state::with(|s| { s.table = report.table; s.error = false;
        s.status = if report.warnings.is_empty() { "已导入 JSON".into() } else { format!("已导入：{}", report.warnings.join("；")) };
    });
    save_local(); render();
}
async fn import_file() {
    match dialog::pick_file(dialog::PickConfig{read:true,copy_to:None},dialog::FilterConfig{multiple:false,extensions:vec!["json".into()],default_directory:String::new(),default_file_name:"courses.json".into()}).await {
        Ok(file) if !file.name.is_empty() => match String::from_utf8(file.data) {
            Ok(text) => import_text(text).await,
            Err(_) => { state::status("JSON 不是 UTF-8 文本",true);render(); }
        },
        Ok(_) => {},
        Err(e) => { state::status(format!("无法读取 JSON 文件：{e}"),true);render(); }
    }
}
async fn json_action(id: &str, payload: &str) {
    match id {
        "json:input" => { state::with(|s|s.json_text=event_value(payload)); return; }
        "json:paste" => match clipboard::read_text().await {
            Ok(text) => { state::with(|s|s.json_text=text); state::status("已粘贴，点击导入文本应用课表",false); }
            Err(e) => state::status(format!("粘贴失败：{e}"),true),
        },
        "json:copy" => {
            let text = state::with(|s|s.json_text.clone());
            match clipboard::write_text(text).await {
                Ok(()) => state::status("文本框内容已复制",false),
                Err(e) => state::status(format!("复制失败：{e}"),true),
            }
        }
        "json:export" => {
            state::with(json_editor::export_to_editor);
            state::status("已用当前课程和设置替换文本框内容",false);
        }
        "json:import" => { import_text(state::with(|s|s.json_text.clone())).await; return; }
        _ => return,
    }
    render();
}
async fn export_file(){let t=state::with(|s|s.table.clone());let data=model::export_json(&t,false).into_bytes();let Ok(session)=dialog::save_file_start(dialog::FilterConfig{multiple:false,extensions:vec!["json".into()],default_directory:String::new(),default_file_name:"courses.json".into()}).await else{return};if dialog::save_file_write_chunk(session.session_id,data).await.is_err()||dialog::save_file_finish(session.session_id).await.is_err(){state::status("导出文件失败",true)}else{state::status("JSON 已导出",false)}render()}
async fn start_download(){if !state::with(|s|s.connected&&!s.busy&&s.pending.is_none()){state::status("请先连接模块并等待当前操作结束",true);render();return}state::with(|s|{s.busy=true;s.status="正在打开设备课程表…".into();s.error=false;});render();let mut p=Vec::new();p.extend_from_slice(&protocol::path(PATH));if request(protocol::OP_OPEN_READ,&p).await.is_err(){state::status("发送读取请求失败",true);state::with(|s|s.busy=false);render();}}
async fn fail_download(message: &str, close: bool) {
    state::with(|s| { s.busy=false; s.download=None; s.status=message.into(); s.error=true; });
    if close { let _=request(protocol::OP_CLOSE_READ,&[]).await; }
    render();
}
async fn drive_download() {
    let Some((offset,want))=state::with(|s|s.download.as_ref().map(|d|(d.data.len() as u32,s.chunk.min(d.remaining())))) else { return; };
    let result = if want == 0 { request(protocol::OP_CLOSE_READ,&[]).await }
        else {
            let mut p=Vec::new();protocol::put_u32(&mut p,offset);protocol::put_u16(&mut p,want as u16);
            request(protocol::OP_READ,&p).await
        };
    if result.is_err() { fail_download("发送读取请求失败，未更改当前课程表",want!=0).await; }
}
fn save_local(){let t=state::with(|s|s.table.clone());let _=std::fs::write("timetable.json",model::export_json(&t,false));}
fn load_local(){if let Ok(x)=std::fs::read_to_string("timetable.json"){if let Ok(r)=model::parse_json(&x){state::with(|s|s.table=r.table);}}}

async fn sync(){let t=state::with(|s|s.table.clone());let data=match model::device_json(&t){Ok(x)=>x.into_bytes(),Err(e)=>{state::status(e,true);render();return}};if data.len()>8191{state::status("设备课程表文件超过8191字节",true);render();return}state::with(|s|{s.busy=true;s.status="正在打开设备课程表文件…".into();s.upload=Some(state::Upload{data,offset:0,crc:0});});let mut p=Vec::new();p.extend_from_slice(&protocol::path(PATH));protocol::put_u32(&mut p,state::with(|s|s.upload.as_ref().map(|u|u.data.len()).unwrap_or(0)) as u32);p.push(1);if request(protocol::OP_OPEN_WRITE,&p).await.is_err(){state::status("发送写入请求失败",true);state::with(|s|s.busy=false);render();}}
async fn drive_upload(){let next=state::with(|s|{let Some(u)=s.upload.as_mut()else{return None};if u.offset>=u.data.len(){return None}let n=s.chunk.min(u.data.len()-u.offset);let off=u.offset;u.offset+=n;Some((off,u.data[off..off+n].to_vec()))});if let Some((off,bytes))=next{let mut p=Vec::with_capacity(4+bytes.len());protocol::put_u32(&mut p,off as u32);p.extend_from_slice(&bytes);if request(protocol::OP_WRITE,&p).await.is_err(){state::status("发送课程数据失败",true);state::with(|s|{s.busy=false;s.upload=None});render();}}else{let data=state::with(|s|s.upload.as_ref().map(|u|u.data.clone()).unwrap_or_default());let crc=protocol::crc32(&data,0xffff_ffff)^0xffff_ffff;state::with(|s|if let Some(u)=s.upload.as_mut(){u.crc=crc});let mut p=Vec::new();protocol::put_u32(&mut p,crc);let _=request(protocol::OP_COMMIT,&p).await;}}

async fn handle_response(r:protocol::Response<'_>){
 let pending=state::with(|s|s.pending.take());let Some((op,req))=pending else{return};
 if req!=r.req||op!=r.op{state::with(|s|s.pending=Some((op,req)));return}
 if r.status!=protocol::ST_OK && op==protocol::OP_READ {
  fail_download(&format!("读取失败：{}；已保留当前课程表",protocol::status_text(r.status)),true).await;return
 }
 if r.status!=protocol::ST_OK{state::with(|s|{s.busy=false;s.upload=None;s.download=None;s.status=format!("设备返回错误：{}",protocol::status_text(r.status));s.error=true;s.connected=op!=protocol::OP_HELLO;});render();return}
 match op{
  protocol::OP_HELLO=>{let chunk=parse_hello(r.payload).unwrap_or(protocol::DEFAULT_CHUNK);state::with(|s|{s.chunk=chunk;s.connected=true;s.busy=false;s.status="模块已连接，可同步课程表".into();s.error=false});let _=request(protocol::OP_GET_ACCESS,&[]).await;render()},
  protocol::OP_GET_ACCESS=>{state::with(|s|if s.connected{s.status="模块已连接，权限已就绪".into()});render()},
  protocol::OP_PING=>{state::with(|s|if s.connected{s.status="模块连接正常".into()});},
  protocol::OP_OPEN_WRITE=>{state::status("正在传输课程数据…",false);render();drive_upload().await},
  protocol::OP_WRITE=>{let ok=r.payload.len()>=8;let next=protocol::get_u32(r.payload,0).unwrap_or(0)as usize;let valid=state::with(|s|s.upload.as_ref().is_some_and(|u|ok&&next==u.offset));if !valid{state::status("设备写入确认无效，已停止同步",true);state::with(|s|{s.busy=false;s.upload=None});render()}else{drive_upload().await}},
  protocol::OP_COMMIT=>{state::with(|s|{s.busy=false;s.upload=None;s.status="同步完成，课程表已提交".into();s.error=false});render()},
  protocol::OP_OPEN_READ=>{
   let Some(size)=protocol::get_u32(r.payload,0)else{fail_download("设备返回了无效文件大小",true).await;return};
   state::with(|s|{s.download=Some(state::Download::new(size));s.status=format!("正在载入手环课程表（{} 字节）…",size);});
   render();drive_download().await
  },
  protocol::OP_READ=>{
   let Some(result)=state::with(|s|s.download.as_mut().map(|d|d.append(r.payload)))else{return};
   match result {
    Ok(_)=>drive_download().await,
    Err(e)=>fail_download(&e,true).await,
   }
  },
  protocol::OP_CLOSE_READ=>{
   let loaded=state::with(|s|{
    s.busy=false;
    let Some(download)=s.download.take()else{return false};
    match json_editor::load_device_json(s,download){
     Ok(())=>true,
     Err(e)=>{s.status=format!("载入失败：{e}；已保留当前课程表");s.error=true;false}
    }
   });
   if loaded { save_local(); }
   render()
  },
  _=>{}
 }
}
async fn receive(encoded:&str){let Ok(bytes)=base64::engine::general_purpose::STANDARD.decode(encoded)else{return};let Some((frame,id))=protocol::unwrap(&bytes)else{return};if id&0xffff_0000!=PREFIX.load(Ordering::SeqCst){return}if let Some(r)=protocol::parse(&frame){if r.flags==1{handle_response(r).await}}}

fn update_table_name(payload: &str) {
    match state::with(|s|json_editor::rename_table(s,&event_value(payload))) {
        Ok(())=>save_local(),
        Err(e)=>state::status(e,true),
    }
    // Keep the focused input intact; the next page render shows saved state.
}

fn update_form(id:&str,value:String){state::with(|s|match id{"course:name"=>s.form.course_name=value,"course:teacher"=>s.form.teacher=value,"course:room"=>s.form.room=value,"course:day"=>s.form.day=value,"course:from"=>s.form.from=value,"course:to"=>s.form.to=value,"course:weeks"=>s.form.weeks=value,_=>{}});}
async fn time_action(id: &str) {
    let parts: Vec<_> = id.split(':').collect();
    let result = if parts.get(1) == Some(&"start") || id == "time:date" {
        let is_date = id == "time:date";
        let index = parts.get(2).and_then(|s|s.parse::<usize>().ok()).unwrap_or(0);
        if index > 2 { return; }
        let current = state::with(|s| if is_date { s.table.start_date.clone() } else { schedule::time_text(s.table.section_starts.get(index).copied().unwrap_or(0)) });
        let answer = dialog::show_dialog(dialog::DialogType::Input,dialog::DialogStyle::Website,dialog::DialogInfo {
            title: if is_date { "修改开课日期".into() } else { format!("修改{}第一节",["上午","下午","晚上"][index]) },
            content: format!("当前：{}。请输入{}",current,if is_date { "YYYY-MM-DD，例如 2026-09-21" } else { "HH:MM，例如 08:10" }),
            buttons: vec![dialog::DialogButton{id:"cancel".into(),primary:false,content:"取消".into()},dialog::DialogButton{id:"save".into(),primary:true,content:"保存".into()}],
        }).await;
        if answer.clicked_btn_id != "save" { return; }
        state::with(|s| if is_date { schedule::set_date(&mut s.table,&answer.input_result) } else { schedule::set_start(&mut s.table,index,&answer.input_result) })
    } else {
        let field = parts.get(1).copied().unwrap_or("");
        let index = if field == "count" { parts.get(2).and_then(|n|n.parse::<usize>().ok()).unwrap_or(99) } else { 0 };
        let direction = parts.last().and_then(|n|n.parse::<i32>().ok()).unwrap_or(0);
        state::with(|s|schedule::adjust(&mut s.table,field,index,direction))
    };
    match result {
        Ok(()) => { state::status("作息已更新，节次时间已重新计算",false); save_local(); }
        Err(e) => state::status(e,true),
    }
    render();
}
async fn reminder_action(id:&str) {
    if id=="pref:back" {state::with(|s|s.preference_page=0);render();return;}
    if let Some(page)=id.strip_prefix("pref:page:").and_then(|n|n.parse::<u8>().ok()) {state::with(|s|s.preference_page=page);render();return;}
    let result=if id=="pref:custom" {
        let answer=dialog::show_dialog(dialog::DialogType::Input,dialog::DialogStyle::Website,dialog::DialogInfo{
            title:"自定义提醒".into(),content:"输入提前分钟数（0–10080），再次输入已选值可取消".into(),
            buttons:vec![dialog::DialogButton{id:"cancel".into(),primary:false,content:"取消".into()},dialog::DialogButton{id:"save".into(),primary:true,content:"确定".into()}],
        }).await;
        if answer.clicked_btn_id!="save"{return;}
        match answer.input_result.trim().parse::<u16>(){Ok(n)=>state::with(|s|reminders::toggle(&mut s.table.settings,n)),Err(_)=>Err("请输入有效分钟数".into())}
    }else{state::with(|s|{
        match id {
            "pref:reminder"=>s.table.settings.reminder_on=!s.table.settings.reminder_on,
            "pref:alarm"=>s.table.settings.alarm_on=!s.table.settings.alarm_on,
            "pref:countdown"=>s.table.settings.countdown_on=!s.table.settings.countdown_on,
            _=>if let Some(n)=id.strip_prefix("pref:time:").and_then(|n|n.parse::<u16>().ok()){return reminders::toggle(&mut s.table.settings,n)}else{return Err("未知提醒设置".into())},
        }Ok(())
    })};
    match result{Ok(())=>{save_local();state::status("提醒设置已保存，同步到手环后生效",false)},Err(e)=>state::status(e,true)}render();
}

async fn ui_event(id:&str,payload:&str){if id.starts_with("pref:"){reminder_action(id).await;return}if id=="table:name"{update_table_name(payload);return}if id.starts_with("json:"){json_action(id,payload).await;return}if id.starts_with("time:"){time_action(id).await;return}if id.starts_with("tab:"){if let Ok(n)=id[4..].parse(){state::with(|s|s.tab=n)}render();return}if id.starts_with("device:"){if let Ok(i)=id[7..].parse::<usize>(){state::with(|s|{if let Some(d)=s.devices.get(i){s.selected_addr=d.addr.clone();s.connected=false}})}render();return}if id.starts_with("course:")&&!id.starts_with("course:delete:"){if id!="course:add"{update_form(id,event_value(payload));return}}match id{"action:devices"=>refresh_devices().await,"action:connect"=>connect().await,"action:sync"=>sync().await,"action:import"=>import_file().await,"action:export"=>export_file().await,"action:download"=>start_download().await,"course:add"=>{let added=state::with(|s|{let f=s.form.clone();let Ok(day)=f.day.parse::<u8>()else{return false};let Ok(from)=f.from.parse::<u8>()else{return false};let to=f.to.parse::<u8>().unwrap_or(from);if f.course_name.trim().is_empty()||day==0||day>7||from==0||to<from{return false}let weeks=model::parse_weeks(Some(&Value::String(f.weeks.clone())),s.table.total_weeks);s.table.courses.push(Course{name:f.course_name,teacher:f.teacher,room:f.room,class_name:String::new(),day,from,to,weeks});true});if added{state::status("课程已添加",false);save_local()}else{state::status("课程字段无效，请检查名称、星期和节次",true)}render()},_ if id.starts_with("course:delete:")=>{if let Ok(i)=id[14..].parse::<usize>(){state::with(|s|{if i<s.table.courses.len(){let _=s.table.courses.remove(i);}});save_local();render()}},_=>{if id.starts_with("course:")||id.starts_with("time:"){update_form(id,event_value(payload));}}}}

impl lifecycle::Guest for TimetablePlugin { async fn on_load(){load_local();} }
impl event::Guest for TimetablePlugin {
 async fn on_event(kind:EventType,payload:String)->String{match kind{EventType::TransportPacket=>receive(&payload).await,EventType::DeviceAction=>refresh_devices().await,EventType::Timer=>if timer_payload(&payload)=="heartbeat"{heartbeat().await},_=>{}}String::new()}
 async fn on_ui_event(id:String,_:event::UiEvent,payload:String)->String{ui_event(&id,&payload).await;String::new()}
 async fn on_ui_render(id:String){state::with(|s|s.root=Some(id));render()}
 async fn on_card_render(_id:String){}
}
export!(TimetablePlugin);

#[cfg(test)]mod tests{use super::*;#[test]fn input_payload(){assert_eq!(event_value(r#"{"target":{"value":"08:00"}}"#),"08:00");}#[test]fn timer_payload_json(){assert_eq!(timer_payload(r#"{"payload":"heartbeat"}"#),"heartbeat");}}
