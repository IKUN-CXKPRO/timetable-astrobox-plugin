use crate::model::Settings;
pub const PRESETS: [(u16,&str);9]=[(0,"开始时"),(5,"5分钟前"),(10,"10分钟前"),(15,"15分钟前"),(30,"30分钟前"),(60,"1小时前"),(1440,"1天前"),(2880,"2天前"),(10080,"1周前")];
pub fn toggle(settings:&mut Settings,minutes:u16)->Result<(),String>{
    if minutes>10080{return Err("最多提前 1 周提醒".into())}
    if let Some(i)=settings.reminder_times.iter().position(|m|*m==minutes){settings.reminder_times.remove(i);}
    else{if settings.reminder_times.len()>=10{return Err("最多选择 10 个提醒时间".into())}settings.reminder_times.push(minutes);settings.reminder_times.sort_unstable();}
    settings.reminder_minutes=settings.reminder_times.first().copied().unwrap_or(0);Ok(())
}
pub fn summary(settings:&Settings)->String{if !settings.reminder_on{"关闭".into()}else{format!("已选 {} 个时间",settings.reminder_times.len())}}
#[cfg(test)]mod tests{use super::*;#[test]fn selections_are_independent(){let mut s=Settings::default();toggle(&mut s,0).unwrap();toggle(&mut s,5).unwrap();assert_eq!(s.reminder_times,vec![0,5,10]);toggle(&mut s,5).unwrap();assert_eq!(s.reminder_times,vec![0,10]);assert!(toggle(&mut s,10081).is_err());}}
