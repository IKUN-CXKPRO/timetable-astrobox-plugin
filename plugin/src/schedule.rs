//! User-facing schedule adjustments; invalid changes leave the table intact.
use crate::model::{MAX_PERIODS, Table, generate_period_times};

pub fn time_text(minutes: u16) -> String {
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}
pub fn parse_time(text: &str) -> Result<u16, String> {
    let (h, m) = text
        .trim()
        .split_once(':')
        .ok_or("请输入 HH:MM 格式的时间")?;
    let h = h.parse::<u16>().map_err(|_| "小时无效")?;
    let m = m.parse::<u16>().map_err(|_| "分钟无效")?;
    if h > 23 || m > 59 {
        return Err("时间范围为 00:00–23:59".into());
    }
    Ok(h * 60 + m)
}
fn regenerate(table: &mut Table) -> Result<(), String> {
    let mut index = 0;
    for section in 0..3 {
        let count = table.period_counts.get(section).copied().unwrap_or(0) as usize;
        let mut end = table.section_starts.get(section).copied().unwrap_or(0) as u32;
        for local in 0..count {
            let duration = if table.settings.same_length {
                table.duration
            } else {
                table
                    .settings
                    .per_period_minutes
                    .get(index)
                    .copied()
                    .filter(|n| *n > 0)
                    .unwrap_or(table.duration)
            };
            end += duration as u32;
            if end >= 1440 {
                return Err("该作息超出当天，请调整首节时间或节数".into());
            }
            if local + 1 < count {
                end += if local % 2 == 0 {
                    table.break_minutes
                } else {
                    table.big_break_minutes
                } as u32;
            }
            index += 1;
        }
    }
    table.period_times = generate_period_times(table);
    Ok(())
}
pub fn adjust(table: &mut Table, field: &str, index: usize, direction: i32) -> Result<(), String> {
    if ![-1, 1].contains(&direction) {
        return Err("无效调整".into());
    }
    let mut next = table.clone();
    match field {
        "count" => {
            if index > 2 {
                return Err("无效时段".into());
            }
            next.period_counts.resize(3, 0);
            next.period_counts[index] =
                (next.period_counts[index] as i32 + direction).clamp(0, 8) as u8;
            if next
                .period_counts
                .iter()
                .map(|n| *n as usize)
                .sum::<usize>()
                > MAX_PERIODS
            {
                return Err("当前模块每天最多支持 16 节课".into());
            }
        }
        "duration" => {
            next.duration = (next.duration as i32 + direction * 5).clamp(20, 120) as u16;
            next.settings.same_length = true;
        }
        "break" => {
            next.break_minutes = (next.break_minutes as i32 + direction * 5).clamp(0, 45) as u16
        }
        "big-break" => {
            next.big_break_minutes =
                (next.big_break_minutes as i32 + direction * 5).clamp(0, 60) as u16
        }
        _ => return Err("未知作息设置".into()),
    }
    regenerate(&mut next)?;
    *table = next;
    Ok(())
}
pub fn set_start(table: &mut Table, index: usize, text: &str) -> Result<(), String> {
    if index > 2 {
        return Err("无效时段".into());
    }
    let mut next = table.clone();
    next.section_starts.resize(3, 0);
    next.section_starts[index] = parse_time(text)?;
    regenerate(&mut next)?;
    *table = next;
    Ok(())
}
pub fn set_date(table: &mut Table, text: &str) -> Result<(), String> {
    let text = text.trim();
    if !text.is_empty()
        && (text.len() != 10 || crate::model::shift_date(text, 0).as_deref() != Some(text))
    {
        return Err("请输入有效的开课日期，例如 2026-09-21".into());
    }
    table.start_date = text.to_owned();
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn screenshot_schedule() {
        let mut t = Table::default();
        t.period_counts = vec![4, 2, 0];
        t.duration = 40;
        set_start(&mut t, 0, "08:10").unwrap();
        set_start(&mut t, 1, "14:30").unwrap();
        let times: Vec<_> = t
            .period_times
            .iter()
            .map(|p| (p.start.as_str(), p.end.as_str()))
            .collect();
        assert_eq!(
            times,
            vec![
                ("08:10", "08:50"),
                ("09:00", "09:40"),
                ("10:00", "10:40"),
                ("10:50", "11:30"),
                ("14:30", "15:10"),
                ("15:20", "16:00")
            ]
        );
    }
    #[test]
    fn controls_recalculate_and_reject_overflow() {
        let mut t = Table::default();
        adjust(&mut t, "count", 2, 1).unwrap();
        assert_eq!(t.period_times.last().unwrap().start, "19:00");
        adjust(&mut t, "duration", 0, -1).unwrap();
        assert_eq!(t.period_times[0].end, "08:40");
        let saved = t.clone();
        assert!(set_start(&mut t, 0, "23:59").is_err());
        assert_eq!(t, saved);
        assert!(set_start(&mut t, 0, "24:00").is_err());
    }
    #[test]
    fn date_validates_calendar() {
        let mut t = Table::default();
        assert!(set_date(&mut t, "2026-02-30").is_err());
        set_date(&mut t, "2028-02-29").unwrap();
        assert_eq!(t.start_date, "2028-02-29");
    }
}
