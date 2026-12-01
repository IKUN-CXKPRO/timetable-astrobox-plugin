//! Independent course-table model and OPPOCourseTable-compatible JSON codec.

use serde_json::{Map, Value, json};

pub const MAX_PERIODS: usize = 16;
pub const MAX_COURSES: usize = 48;

#[derive(Clone, Debug, PartialEq)]
pub struct PeriodTime { pub period: u8, pub start: String, pub end: String }

#[derive(Clone, Debug, PartialEq)]
pub struct Course {
    pub name: String, pub teacher: String, pub room: String, pub class_name: String,
    pub day: u8, pub from: u8, pub to: u8, pub weeks: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub week_offset: i32, pub same_length: bool, pub per_period_minutes: Vec<u16>,
    pub reminder_on: bool, pub reminder_minutes: u16, pub reminder_times: Vec<u16>,
    pub alarm_on: bool, pub countdown_on: bool, pub theme_id: String,
    pub extras: Map<String, Value>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub name: String, pub start_date: String, pub total_weeks: u8,
    pub period_counts: Vec<u8>, pub section_starts: Vec<u16>, pub duration: u16,
    pub break_minutes: u16, pub big_break_minutes: u16,
    pub period_times: Vec<PeriodTime>, pub courses: Vec<Course>, pub settings: Settings,
    pub extras: Map<String, Value>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImportReport { pub table: Table, pub warnings: Vec<String>, pub has_time_fields: bool }

impl Default for Settings {
    fn default() -> Self { Self { week_offset: 0, same_length: true, per_period_minutes: vec![], reminder_on: true, reminder_minutes: 10, reminder_times: vec![10], alarm_on: false, countdown_on: false, theme_id: "ink".into(), extras: Map::new() } }
}

impl Default for Table {
    fn default() -> Self {
        let mut t = Self { name: "我的课表".into(), start_date: String::new(), total_weeks: 18,
            period_counts: vec![4,4,0], section_starts: vec![480,840,1140], duration:45,
            break_minutes:10, big_break_minutes:20, period_times: vec![], courses: vec![], settings: Settings::default(), extras: Map::new() };
        t.period_times = generate_period_times(&t);
        t
    }
}

fn key<'a>(m: &'a Map<String, Value>, names: &[&str]) -> Option<&'a Value> {
    for n in names { if let Some(v)=m.get(*n) { return Some(v); } }
    let lower: Vec<String> = names.iter().map(|n| n.to_ascii_lowercase()).collect();
    m.iter().find(|(k,_)| lower.iter().any(|n| n == &k.to_ascii_lowercase())).map(|(_,v)| v)
}
fn strv(v: Option<&Value>, default: &str) -> String { v.and_then(Value::as_str).unwrap_or(default).to_owned() }
fn u16v(v: Option<&Value>, default: u16) -> u16 { v.and_then(|x| x.as_u64()).and_then(|x| u16::try_from(x).ok()).unwrap_or(default) }
fn i32v(v: Option<&Value>, default: i32) -> i32 { v.and_then(|x| x.as_i64()).and_then(|x| i32::try_from(x).ok()).unwrap_or(default) }
fn boolv(v: Option<&Value>, default: bool) -> bool { v.and_then(Value::as_bool).unwrap_or(default) }
fn array_u8(v: Option<&Value>) -> Vec<u8> { v.and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_u64().and_then(|n| u8::try_from(n).ok())).collect()).unwrap_or_default() }

fn time_minutes(s: &str) -> Option<u16> { let mut it=s.split(':'); let h=it.next()?.parse::<u16>().ok()?; let m=it.next()?.parse::<u16>().ok()?; (h<24&&m<60).then_some(h*60+m) }
fn time_string(n: u16) -> String { format!("{:02}:{:02}", (n/60)%24, n%60) }
fn parse_time_pair(v: &Value) -> Option<(String,String)> {
    match v {
        Value::Object(m) => { let s=strv(key(m,&["start","s","开始"]),""); let e=strv(key(m,&["end","e","结束"]),""); (time_minutes(&s).is_some()&&time_minutes(&e).is_some()).then_some((s,e)) }
        Value::Array(a) if a.len()>=2 => { let s=strv(a.get(0),""); let e=strv(a.get(1),""); (time_minutes(&s).is_some()&&time_minutes(&e).is_some()).then_some((s,e)) }
        Value::String(s) => { let p=s.split_once('-').or_else(||s.split_once('~'))?; (time_minutes(p.0.trim()).is_some()&&time_minutes(p.1.trim()).is_some()).then_some((p.0.trim().into(),p.1.trim().into())) }
        _ => None,
    }
}

pub fn parse_json(text: &str) -> Result<ImportReport, String> {
    let root: Value = serde_json::from_str(text).map_err(|e| format!("JSON 格式错误：{e}"))?;
    let empty = Map::new();
    let obj = root.get("table").or_else(||root.get("data")).and_then(Value::as_object).or_else(||root.as_object()).unwrap_or(&empty);
    let mut t=Table::default(); let mut warnings=Vec::new();
    t.name=strv(key(obj,&["name","tableName","课表名"]),&t.name);
    t.start_date=strv(key(obj,&["startDate","start_date","开始日期"]),"");
    t.total_weeks=u16v(key(obj,&["totalWeeks","weeksTotal","总周数"]),18).clamp(1,32) as u8;
    t.duration=u16v(key(obj,&["dt","periodMinutes","每节时长"]),45).clamp(1,180);
    t.break_minutes=u16v(key(obj,&["breakMinutes","课间"]),10).min(120);
    t.big_break_minutes=u16v(key(obj,&["bigBreakMinutes","大课间"]),20).min(180);
    let has_time = key(obj,&["pc","periodCounts","periodCount","节数","ps","periodStarts","sectionStart","首节时间","dt","periodMinutes","每节时长","breakMinutes","课间","bigBreakMinutes","大课间","periodTimes","times","每节时间"]).is_some();
    let has_pc = key(obj,&["pc","periodCounts","periodCount","节数"]).is_some();
    let has_ps = key(obj,&["ps","periodStarts","sectionStart","首节时间"]).is_some();
    if let Some(v)=key(obj,&["pc","periodCounts","periodCount","节数"]) { let a=array_u8(Some(v)); if !a.is_empty(){t.period_counts=a.into_iter().take(3).map(|n|n.min(8)).collect(); while t.period_counts.len()<3{t.period_counts.push(0);} } }
    if let Some(v)=key(obj,&["ps","periodStarts","sectionStart","首节时间"]) { if let Some(a)=v.as_array(){let starts:Vec<u16>=a.iter().filter_map(|x|x.as_str().and_then(time_minutes)).collect(); if !starts.is_empty(){t.section_starts=starts.into_iter().take(3).collect(); while t.section_starts.len()<3{t.section_starts.push(0);} }} }
    let explicit_times = key(obj,&["periodTimes","times","每节时间"]).and_then(Value::as_array).map(|a| a.iter().filter_map(parse_time_pair).enumerate().map(|(i,(s,e))|PeriodTime{period:(i+1) as u8,start:s,end:e}).collect::<Vec<_>>()).unwrap_or_default();
    let has_explicit_times = !explicit_times.is_empty();
    if has_explicit_times { t.period_times=explicit_times; let old_counts=t.period_counts.clone(); let old_starts=t.section_starts.clone(); infer_counts_and_starts(&mut t); if has_pc{t.period_counts=old_counts;} if has_ps{t.section_starts=old_starts;} }
    else if has_time { t.period_times=generate_period_times(&t); }
    let settings = key(obj,&["settings"]).and_then(Value::as_object);
    if let Some(s)=settings { t.settings.week_offset=i32v(key(s,&["weekOffset"]),0); t.settings.same_length=boolv(key(s,&["sameLength"]),true); t.settings.per_period_minutes=key(s,&["perPeriodMinutes"]).map(|v|v.as_array().unwrap_or(&vec![]).iter().filter_map(|x|x.as_u64().and_then(|n|u16::try_from(n).ok())).collect()).unwrap_or_default(); t.settings.reminder_on=boolv(key(s,&["reminderOn"]),true); t.settings.reminder_minutes=u16v(key(s,&["reminderMinutes"]),10); t.settings.reminder_times = if let Some(value)=key(s,&["reminderTimes"]) {
        let values=value.as_array().ok_or("reminderTimes 必须是分钟数数组")?;
        let mut times=Vec::new();
        for value in values {let n=value.as_u64().filter(|n|*n<=10080).ok_or("提醒时间范围为 0–10080 分钟")? as u16;if !times.contains(&n){times.push(n);}}
        times.sort_unstable();if times.len()>10{return Err("最多选择 10 个提醒时间".into())}times
    }else{if t.settings.reminder_minutes>10080{return Err("提醒时间范围为 0–10080 分钟".into())}vec![t.settings.reminder_minutes]};
    t.settings.reminder_minutes=t.settings.reminder_times.first().copied().unwrap_or(0);
    t.settings.alarm_on=boolv(key(s,&["alarmOn"]),false);t.settings.countdown_on=boolv(key(s,&["countdownOn"]),false);
    t.settings.theme_id=strv(key(s,&["themeId"]),"ink"); t.settings.extras=s.iter().filter(|(k,_)|!["weekOffset","sameLength","perPeriodMinutes","reminderOn","reminderMinutes","reminderTimes","alarmOn","countdownOn","themeId"].contains(&k.as_str())).map(|(k,v)|(k.clone(),v.clone())).collect(); }
    let courses_v=key(obj,&["courses","lessons","课程"]).and_then(Value::as_array).cloned().unwrap_or_default();
    for (idx,cv) in courses_v.iter().enumerate() {
        let Some(c)=cv.as_object() else { warnings.push(format!("第{}项课程不是对象，已跳过",idx+1)); continue; };
        let day=u16v(key(c,&["day","dayOfWeek","d","星期","weekday"]),0) as u8; let from=u16v(key(c,&["from","startPeriod","sp","起始节"]),0) as u8; let to=u16v(key(c,&["to","endPeriod","ep","结束节"]),from as u16) as u8;
        if day==0||day>7||from==0||from>MAX_PERIODS as u8||to<from||to>MAX_PERIODS as u8 { warnings.push(format!("第{}项课程的星期或节次无效，已跳过",idx+1)); continue; }
        let weeks=parse_weeks(key(c,&["weeks","w","周次"]),t.total_weeks); let name=strv(key(c,&["name","n","课程名","课程名称","title"]),"");
        if name.is_empty(){warnings.push(format!("第{}项课程没有名称，已跳过",idx+1));continue;}
        t.courses.push(Course{name,teacher:strv(key(c,&["teacher","t","老师","教师","任课教师"]),""),room:strv(key(c,&["room","r","教室","地点","location"]),""),class_name:strv(key(c,&["class","className","班级"]),""),day,from,to,weeks});
    }
    if t.courses.len()>MAX_COURSES { warnings.push(format!("课程超过{}条，已截断",MAX_COURSES)); t.courses.truncate(MAX_COURSES); }
    t.extras=obj.iter().filter(|(k,_)|!["name","tableName","课表名","startDate","start_date","开始日期","totalWeeks","weeksTotal","总周数","pc","periodCounts","periodCount","节数","ps","periodStarts","sectionStart","首节时间","dt","periodMinutes","每节时长","breakMinutes","课间","bigBreakMinutes","大课间","periodTimes","times","每节时间","settings","courses","lessons","课程"].contains(&k.as_str())).map(|(k,v)|(k.clone(),v.clone())).collect();
    if !has_explicit_times { t.period_times=generate_period_times(&t); }
    if t.period_times.len()>MAX_PERIODS { warnings.push(format!("节次超过{}节，已截断",MAX_PERIODS));t.period_times.truncate(MAX_PERIODS); }
    Ok(ImportReport{table:t,warnings,has_time_fields:has_time})
}

fn infer_counts_and_starts(t:&mut Table){
    let mut gaps=Vec::new(); for p in t.period_times.windows(2){if let(Some(a),Some(b))=(time_minutes(&p[0].end),time_minutes(&p[1].start)){gaps.push(b.saturating_sub(a));}}
    // For an even number of gaps use the lower middle: the large lunch gap
    // must remain an outlier when only two sections are present.
    let median={let mut x=gaps.clone();x.sort_unstable();if x.is_empty(){10}else{x[(x.len()-1)/2]}};
    let mut counts=Vec::new(); let mut starts=Vec::new(); let mut current=1; let mut last_end=None;
    for p in &t.period_times { let ps=time_minutes(&p.start).unwrap_or(0); if last_end.map(|e|ps>e+median+5).unwrap_or(true){if !starts.is_empty(){counts.push(current);} starts.push(ps); current=1;} else {current+=1;} last_end=time_minutes(&p.end); } if !starts.is_empty(){counts.push(current);} while counts.len()<3{counts.push(0);}while starts.len()<3{starts.push(0);} t.period_counts=counts.into_iter().take(3).collect();t.section_starts=starts.into_iter().take(3).collect();
}

pub fn generate_period_times(t:&Table)->Vec<PeriodTime>{
    let mut out=Vec::new(); let mut global=0usize;
    for section in 0..3 { let count=*t.period_counts.get(section).unwrap_or(&0) as usize; if count==0{continue;} let mut cursor=*t.section_starts.get(section).unwrap_or(&0); for local in 0..count { if out.len()>=MAX_PERIODS{break;} let d=if t.settings.same_length{t.duration}else{t.settings.per_period_minutes.get(global).copied().filter(|n|*n>0).unwrap_or(t.duration)}; let start=cursor; let end=start+d; out.push(PeriodTime{period:(global+1) as u8,start:time_string(start),end:time_string(end)}); cursor=end; if local+1<count { let br=if local%2==0{t.break_minutes}else{t.big_break_minutes}; cursor=cursor.saturating_add(br); } global+=1; } } out
}

pub fn parse_weeks(v:Option<&Value>, total:u8)->Vec<u8>{
    let Some(v)=v else{return (1..=total).collect()}; let mut out=Vec::new();
    fn add(out:&mut Vec<u8>, n:i64,total:u8){if n>=1&&n<=total as i64{out.push(n as u8)}}
    match v { Value::Array(a)=>for x in a {if let Some(n)=x.as_i64(){add(&mut out,n,total)}else if let Some(s)=x.as_str(){parse_week_string(s,&mut out,total)}}, Value::Number(n)=>if let Some(i)=n.as_i64(){add(&mut out,i,total)}, Value::String(s)=>parse_week_string(s,&mut out,total), Value::Object(m)=>{let a=u16v(key(m,&["weekStart","start"]),1);let b=u16v(key(m,&["weekEnd","end"]),total as u16);for n in a..=b.min(total as u16){out.push(n as u8)}}, _=>{} }
    out.sort_unstable();out.dedup();out
}
fn parse_week_string(s:&str,out:&mut Vec<u8>,total:u8){for part in s.replace('，',",").replace('、',",").split(','){let p=part.trim().to_ascii_lowercase();if p.is_empty(){continue} if p=="odd"||p=="奇"||p=="奇数"{for n in (1..=total).step_by(2){out.push(n)}continue} if p=="even"||p=="偶"||p=="偶数"{for n in (2..=total).step_by(2){out.push(n)}continue} if let Some((a,b))=p.split_once('-').or_else(||p.split_once('~')){if let(Ok(a),Ok(b))=(a.trim().parse::<i64>(),b.trim().parse::<i64>()){for n in a..=b{if n>=1&&n<=total as i64{out.push(n as u8)}}}}else if let Ok(n)=p.parse::<i64>(){if n>=1&&n<=total as i64{out.push(n as u8)}}}}

pub fn export_json(t:&Table, expand_weeks:bool)->String{
    let mut root= t.extras.clone(); root.insert("name".into(),json!(t.name));root.insert("startDate".into(),json!(t.start_date));root.insert("totalWeeks".into(),json!(t.total_weeks));root.insert("pc".into(),json!(t.period_counts));root.insert("ps".into(),json!(t.section_starts.iter().map(|n|time_string(*n)).collect::<Vec<_>>()));root.insert("dt".into(),json!(t.duration));root.insert("breakMinutes".into(),json!(t.break_minutes));root.insert("bigBreakMinutes".into(),json!(t.big_break_minutes));root.insert("periodTimes".into(),json!(t.period_times.iter().map(|p|json!({"period":p.period,"start":p.start,"end":p.end})).collect::<Vec<_>>()));
    root.insert("courses".into(),json!(t.courses.iter().map(|c|{let weeks=if expand_weeks&&c.weeks.is_empty(){(1..=t.total_weeks).collect()}else{c.weeks.clone()};json!({"name":c.name,"teacher":c.teacher,"room":c.room,"class":c.class_name,"day":c.day,"from":c.from,"to":c.to,"weeks":weeks})}).collect::<Vec<_>>()));
    let mut s=t.settings.extras.clone();s.insert("weekOffset".into(),json!(t.settings.week_offset));s.insert("sameLength".into(),json!(t.settings.same_length));s.insert("perPeriodMinutes".into(),json!(t.settings.per_period_minutes));s.insert("reminderOn".into(),json!(t.settings.reminder_on));s.insert("reminderMinutes".into(),json!(t.settings.reminder_times.first().copied().unwrap_or(0)));s.insert("reminderTimes".into(),json!(t.settings.reminder_times));s.insert("alarmOn".into(),json!(t.settings.alarm_on));s.insert("countdownOn".into(),json!(t.settings.countdown_on));s.insert("themeId".into(),json!(t.settings.theme_id));root.insert("settings".into(),Value::Object(s));serde_json::to_string_pretty(&Value::Object(root)).unwrap_or_else(|_|"{}".into())
}

pub fn device_json(t:&Table)->Result<String,String>{
    if t.period_times.len()>MAX_PERIODS{return Err("设备最多支持16节课".into())} if t.courses.len()>MAX_COURSES{return Err("设备最多支持48门课程".into())} if t.start_date.is_empty(){return Err("请先设置开课日期".into())} let mut x=t.clone(); if x.settings.week_offset!=0 {if let Some(d)=shift_date(&x.start_date,-x.settings.week_offset*7){x.start_date=d;}} Ok(export_json(&x,true))
}

pub fn shift_date(s:&str,delta:i32)->Option<String>{let (y,m,d)=parse_date(s)?;let n=days_from_civil(y,m,d)+delta as i64;civil_from_days(n)}
fn parse_date(s:&str)->Option<(i64,u32,u32)>{let mut i=s.split('-');Some((i.next()?.parse().ok()?,i.next()?.parse().ok()?,i.next()?.parse().ok()?))}
fn days_from_civil(y:i64,m:u32,d:u32)->i64{let y=y-(m<=2) as i64;let era=(if y>=0{y}else{y-399})/400;let yoe=y-era*400;let mp=m as i64+if m>2{-3}else{9};let doy=(153*mp+2)/5+d as i64-1;let doe=yoe*365+yoe/4-yoe/100+doy;era*146097+doe-719468}
fn civil_from_days(z:i64)->Option<String>{let z=z+719468;let era=(if z>=0{z}else{z-146096})/146097;let doe=z-era*146097;let yoe=(doe-doe/1460+doe/36524-doe/146096)/365;let mut y=yoe+era*400;let doy=doe-(365*yoe+yoe/4-yoe/100);let mp=(5*doy+2)/153;let d=doy-(153*mp+2)/5+1;let m=mp+if mp<10{3}else{-9};if m<=2{y+=1;}Some(format!("{y:04}-{m:02}-{d:02}"))}

#[cfg(test)]
mod tests {
 use super::*;
 #[test] fn reminder_options_roundtrip(){
  let old=parse_json(r#"{"settings":{"reminderMinutes":15},"courses":[]}"#).unwrap();assert_eq!(old.table.settings.reminder_times,vec![15]);
  let report=parse_json(r#"{"settings":{"reminderOn":true,"reminderTimes":[10,0,5,5],"alarmOn":true,"countdownOn":true,"themeId":"ink"},"courses":[]}"#).unwrap();
  let text=export_json(&report.table,false);let restored=parse_json(&text).unwrap().table;
  assert_eq!(restored.settings.reminder_times,vec![0,5,10]);assert!(restored.settings.alarm_on && restored.settings.countdown_on);
  assert!(parse_json(r#"{"settings":{"reminderTimes":[10081]}}"#).is_err());
  let empty=parse_json(r#"{"settings":{"reminderOn":false,"reminderTimes":[]}}"#).unwrap();assert!(empty.table.settings.reminder_times.is_empty());
 }
 #[test] fn sections_reset_and_alternate_breaks(){let t=Table::default();let p=&t.period_times;assert_eq!(p[0].start,"08:00");assert_eq!(p[1].start,"08:55");assert_eq!(p[2].start,"10:00");assert_eq!(p[4].start,"14:00");}
 #[test] fn aliases_and_empty_weeks(){let r=parse_json(r#"{"table":{"课程":[{"课程名":"数学","星期":1,"起始节":1,"结束节":2,"周次":"1-2,4"}],"startDate":"2026-09-21"}}"#).unwrap();assert_eq!(r.table.courses[0].weeks,vec![1,2,4]);assert_eq!(r.table.courses[0].name,"数学");}
 #[test] fn roundtrip_preserves_periods(){let r=parse_json(r#"{"name":"x","pc":[2,0,0],"ps":["08:00"],"periodTimes":[{"period":1,"start":"08:00","end":"08:30"},{"period":2,"start":"08:40","end":"09:20"}],"courses":[]}"#).unwrap();assert_eq!(r.table.period_times[1].end,"09:20");let out=export_json(&r.table,false);assert!(out.contains("09:20"));}
 #[test] fn inferred_counts_and_week_parity(){let r=parse_json(r#"{"periodTimes":["08:00-08:45","08:55-09:40","14:00-14:45"],"courses":[{"name":"x","day":1,"from":1,"weeks":"odd"}]}"#).unwrap();assert_eq!(r.table.period_counts[0],2);assert_eq!(r.table.period_counts[1],1);assert_eq!(r.table.courses[0].weeks,vec![1,3,5,7,9,11,13,15,17]);}
 #[test] fn device_normalizes_offset(){let mut t=Table::default();t.start_date="2026-09-21".into();t.settings.week_offset=1;let s=device_json(&t).unwrap();assert!(s.contains("2026-09-14"));}
}
