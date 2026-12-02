use crate::{
    model::{self, ImportReport, Table},
    state::AppState,
};
use serde_json::{json, Map, Value};

struct ConvertedJson {
    value: Value,
    warnings: Vec<String>,
}

fn first<'a>(obj: &'a Map<String, Value>, keys: &[&str]) -> Option<&'a Value> {
    keys.iter().find_map(|key| obj.get(*key))
}

fn text(obj: &Map<String, Value>, keys: &[&str]) -> Option<String> {
    first(obj, keys).and_then(Value::as_str).map(str::to_owned)
}

fn integer(value: Option<&Value>) -> Option<i64> {
    value
        .and_then(|value| value.as_i64().or_else(|| value.as_str()?.trim().parse().ok()))
}

fn object_value<'a>(value: Option<&'a Value>) -> Option<&'a Map<String, Value>> {
    value.and_then(Value::as_object)
}

fn normalize_date(value: Option<String>) -> Option<String> {
    let value = value?;
    let parts: Vec<_> = value
        .split(|c| c == '/' || c == '.' || c == '-')
        .collect();
    if parts.len() >= 3 && parts[0].len() == 4 {
        let year = parts[0].parse::<u16>().ok()?;
        let month = parts[1].parse::<u8>().ok()?;
        let day = parts[2].chars().take(2).collect::<String>().parse::<u8>().ok()?;
        if (1..=12).contains(&month) && (1..=31).contains(&day) {
            return Some(format!("{year:04}-{month:02}-{day:02}"));
        }
    }
    Some(value)
}

fn clock_minutes(value: &str) -> Option<u16> {
    let mut parts = value.trim().split(':');
    let hour = parts.next()?.parse::<u16>().ok()?;
    let minute = parts.next()?.parse::<u16>().ok()?;
    (hour < 24 && minute < 60).then_some(hour * 60 + minute)
}

fn clock_text(value: &str) -> Option<String> {
    let minutes = clock_minutes(value)?;
    Some(format!("{:02}:{:02}", minutes / 60, minutes % 60))
}

fn time_range(value: &Value) -> Option<(String, String)> {
    let (start, end) = match value {
        Value::String(value) => value
            .split_once('-')
            .or_else(|| value.split_once('~'))
            .map(|(start, end)| (start.trim().to_owned(), end.trim().to_owned()))?,
        Value::Array(values) if values.len() >= 2 => (
            values.first()?.as_str()?.trim().to_owned(),
            values.get(1)?.as_str()?.trim().to_owned(),
        ),
        Value::Object(object) => (
            text(object, &["start", "startTime", "s", "开始"] )?,
            text(object, &["end", "endTime", "e", "结束"] )?,
        ),
        _ => return None,
    };
    Some((clock_text(&start)?, clock_text(&end)?))
}

fn collect_group(value: &Value, group: &mut Vec<(u8, String, String)>) {
    match value {
        Value::Object(object) => {
            let mut entries: Vec<_> = object
                .iter()
                .filter_map(|(key, value)| Some((key.parse::<u8>().ok()?, value)))
                .collect();
            entries.sort_by_key(|(key, _)| *key);
            for (key, value) in entries {
                if let Some((start, end)) = time_range(value) {
                    group.push((key, start, end));
                }
            }
        }
        Value::Array(values) => {
            for (index, value) in values.iter().enumerate() {
                if let Some((start, end)) = time_range(value) {
                    group.push(((index + 1) as u8, start, end));
                }
            }
        }
        _ => {}
    }
}

fn config_value(obj: &Map<String, Value>, key: &str) -> Option<Value> {
    match obj.get(key) {
        Some(Value::Object(value)) => Some(Value::Object(value.clone())),
        Some(Value::String(value)) => serde_json::from_str(value).ok(),
        _ => None,
    }
}

fn weeks_for_nexio(course: &Map<String, Value>, total_weeks: u8) -> Vec<Value> {
    if let Some(values) = course.get("selectedWeeks").and_then(Value::as_array) {
        if !values.is_empty() {
            return values.clone();
        }
    }
    let start = integer(course.get("startWeek")).unwrap_or(1).max(1) as u8;
    let end = integer(course.get("endWeek"))
        .unwrap_or(total_weeks as i64)
        .clamp(start as i64, total_weeks as i64) as u8;
    let week_type = integer(course.get("weekType")).unwrap_or(0);
    (start..=end)
        .filter(|week| match week_type {
            1 => week % 2 == 1,
            2 => week % 2 == 0,
            _ => true,
        })
        .map(|week| json!(week))
        .collect()
}

/// Convert Nexio share/single-backup JSON to the plugin's device JSON model.
/// Nexio's public JSON is a data contract, so this intentionally copies fields
/// rather than depending on Nexio's Kotlin implementation.
fn convert_nexio(value: &Value) -> Option<ConvertedJson> {
    let root = value
        .get("table")
        .or_else(|| value.get("data"))
        .unwrap_or(value);
    let object = root.as_object()?;
    let courses = object.get("courses")?.as_array()?;
    let looks_like_nexio = object.contains_key("schedule_name")
        || object.contains_key("semester_settings")
        || object.contains_key("time_config")
        || object.contains_key("times")
        || courses.iter().any(|course| {
            course.as_object().is_some_and(|course| {
                course.contains_key("dayOfWeek")
                    || course.contains_key("startSection")
                    || course.contains_key("selectedWeeks")
            })
        });
    if !looks_like_nexio {
        return None;
    }

    let settings = object_value(object.get("settings"));
    let semester = object_value(object.get("semester_settings"));
    let time_config = config_value(object, "time_config");
    let time_config_object = time_config.as_ref().and_then(Value::as_object);

    let total_weeks = integer(
        settings
            .and_then(|value| first(value, &["total_weeks", "totalWeeks"]))
            .or_else(|| semester.and_then(|value| first(value, &["total_weeks", "totalWeeks"])))
            .or_else(|| object.get("totalWeeks")),
    )
    .unwrap_or(20)
    .clamp(1, 32) as u8;

    let mut groups: [Vec<(u8, String, String)>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    if let Some(times) = object_value(object.get("times")) {
        for (index, name) in ["morning", "afternoon", "evening"].iter().enumerate() {
            if let Some(value) = times.get(*name) {
                collect_group(value, &mut groups[index]);
            }
        }
    }
    if groups.iter().all(Vec::is_empty) {
        if let Some(section_times) = time_config_object
            .and_then(|value| value.get("sectionTimes"))
            .and_then(Value::as_object)
        {
            for (key, value) in section_times {
                let Some((group_name, index)) = key.split_once('_') else { continue };
                let group_index = match group_name {
                    "morning" => 0,
                    "afternoon" => 1,
                    "evening" => 2,
                    _ => continue,
                };
                let Some(index) = index.parse::<u8>().ok() else { continue };
                if let Some((start, end)) = time_range(value) {
                    groups[group_index].push((index, start, end));
                }
            }
            for group in &mut groups {
                group.sort_by_key(|(index, _, _)| *index);
            }
        }
    }

    let configured_counts = ["morning_sections", "afternoon_sections", "evening_sections"]
        .map(|key| {
            settings
                .and_then(|value| integer(value.get(key)))
                .or_else(|| time_config_object.and_then(|value| integer(value.get(match key {
                    "morning_sections" => "morningSections",
                    "afternoon_sections" => "afternoonSections",
                    _ => "eveningSections",
                }))))
        });
    let counts: Vec<u8> = groups
        .iter()
        .enumerate()
        .map(|(index, group)| configured_counts[index].unwrap_or(group.len() as i64).clamp(0, 8) as u8)
        .collect();

    let mut period_times = Vec::new();
    let mut period = 1u8;
    for group in &groups {
        for (_, start, end) in group {
            period_times.push(json!({"period": period, "start": start, "end": end}));
            period = period.saturating_add(1);
        }
    }
    let starts: Vec<Value> = groups
        .iter()
        .map(|group| group.first().map(|(_, start, _)| json!(start)).unwrap_or(Value::Null))
        .collect();

    let duration = period_times
        .first()
        .and_then(|value| time_range(value))
        .and_then(|(start, end)| Some(clock_minutes(&end)? - clock_minutes(&start)?));

    let mut converted_courses = Vec::new();
    let mut warnings = vec!["已识别 Nexio 课表 JSON，已自动转换为环间课程表格式".to_owned()];
    for (index, raw_course) in courses.iter().enumerate() {
        let Some(course) = raw_course.as_object() else {
            warnings.push(format!("Nexio 第{}项课程不是对象，已跳过", index + 1));
            continue;
        };
        let day = integer(first(course, &["dayOfWeek", "day"]))
            .unwrap_or_default()
            .clamp(0, 255) as u8;
        let from = integer(first(course, &["startSection", "from"]))
            .unwrap_or_default()
            .clamp(0, 255) as u8;
        let to = integer(first(course, &["endSection", "to"]))
            .unwrap_or(from as i64)
            .clamp(0, 255) as u8;
        let mut converted = Map::new();
        converted.insert("name".into(), json!(text(course, &["name", "title"]).unwrap_or_default()));
        converted.insert("teacher".into(), json!(text(course, &["teacher"]).unwrap_or_default()));
        converted.insert(
            "room".into(),
            json!(text(course, &["classroom", "location", "room", "position"]).unwrap_or_default()),
        );
        converted.insert("class".into(), json!(text(course, &["class", "className"]).unwrap_or_default()));
        converted.insert("day".into(), json!(day));
        converted.insert("from".into(), json!(from));
        converted.insert("to".into(), json!(to));
        converted.insert("weeks".into(), Value::Array(weeks_for_nexio(course, total_weeks)));
        if course.get("isCustomTime").and_then(Value::as_bool) == Some(true) {
            warnings.push(format!("Nexio 第{}项课程使用自定义时间，设备将按节次时间同步", index + 1));
        }
        converted_courses.push(Value::Object(converted));
    }

    let mut normalized = Map::new();
    normalized.insert(
        "name".into(),
        json!(text(object, &["schedule_name", "name"]).unwrap_or_else(|| "Nexio 课表".into())),
    );
    normalized.insert(
        "startDate".into(),
        json!(normalize_date(
            settings
                .and_then(|value| text(value, &["class_start_time", "startDate"]))
                .or_else(|| semester.and_then(|value| text(value, &["class_start_time", "startDate"])))
                .or_else(|| text(object, &["startDate"]))
        )
        .unwrap_or_default()),
    );
    normalized.insert("totalWeeks".into(), json!(total_weeks));
    let has_time_data = !period_times.is_empty() || counts.iter().any(|count| *count > 0);
    if has_time_data {
        normalized.insert("pc".into(), json!(counts));
        normalized.insert("ps".into(), Value::Array(starts));
    }
    if let Some(duration) = duration {
        normalized.insert("dt".into(), json!(duration));
    }
    if !period_times.is_empty() {
        normalized.insert("periodTimes".into(), Value::Array(period_times));
    }
    normalized.insert("courses".into(), Value::Array(converted_courses));
    if let Some(minutes) = settings
        .and_then(|value| integer(first(value, &["pre_class_reminder_minutes"])))
    {
        let minutes = minutes.clamp(0, 10080);
        normalized.insert(
            "settings".into(),
            json!({"reminderOn": true, "reminderMinutes": minutes, "reminderTimes": [minutes]}),
        );
    }
    Some(ConvertedJson { value: Value::Object(normalized), warnings })
}

pub fn prepare_import(text: &str, current: &Table) -> Result<ImportReport, String> {
    let value: Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("JSON 格式错误：{e}"))?;
    let root = value
        .get("table")
        .or_else(|| value.get("data"))
        .unwrap_or(&value);
    if !root.is_object() {
        return Err("请填入课程表 JSON 对象".into());
    }
    let converted = convert_nexio(&value);
    let (source, conversion_warnings) = match converted {
        Some(converted) => (converted.value, converted.warnings),
        None => (value, Vec::new()),
    };
    let mut report = model::parse_json(&source.to_string())?;
    report.warnings.splice(0..0, conversion_warnings);
    if !report.has_time_fields {
        report.table.period_counts = current.period_counts.clone();
        report.table.section_starts = current.section_starts.clone();
        report.table.duration = current.duration;
        report.table.break_minutes = current.break_minutes;
        report.table.big_break_minutes = current.big_break_minutes;
        report.table.period_times = current.period_times.clone();
        report.table.settings.same_length = current.settings.same_length;
        report.table.settings.per_period_minutes = current.settings.per_period_minutes.clone();
    }
    Ok(report)
}
pub fn export_to_editor(s: &mut AppState) {
    s.json_text = model::export_json(&s.table, false);
}

/// Apply a fully received device file atomically; never inherit local settings.
pub fn load_device_json(s: &mut AppState, download: crate::state::Download) -> Result<(), String> {
    if download.remaining() != 0 { return Err("手环课程表读取不完整".into()); }
    let text = String::from_utf8(download.data).map_err(|_| "手环 JSON 不是 UTF-8 文本")?;
    let report = prepare_import(&text, &Table::default())?;
    s.table = report.table;
    s.json_text = text;
    s.form = Default::default();
    s.error = false;
    s.status = if report.warnings.is_empty() { "已载入手环课程表，课程和设置已更新".into() }
        else { format!("已载入手环课程表：{}", report.warnings.join("；")) };
    Ok(())
}

pub fn rename_table(s: &mut AppState, name: &str) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() { return Err("课程表名称不能为空".into()); }
    s.table.name = name.into();
    s.error = false;
    s.status = "课程表名称已保存，可同步到手环".into();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn export_replaces_text_and_preserves_current_settings() {
        let mut s = AppState::default();
        s.json_text = "old invalid text".into();
        s.table.name = "中文课表".into();
        s.table.duration = 40;
        s.table.period_times = model::generate_period_times(&s.table);
        export_to_editor(&mut s);
        let report = prepare_import(&s.json_text, &Table::default()).unwrap();
        assert_eq!(report.table.name, "中文课表");
        assert_eq!(report.table.duration, 40);
        assert_eq!(report.table.period_times, s.table.period_times);
    }
    #[test]
    fn text_import_reports_errors_and_preserves_custom_times() {
        let mut current = Table::default();
        current.period_times[0].end = "08:37".into();
        assert!(prepare_import("invalid", &current).is_err());
        assert!(prepare_import("[]", &current).is_err());
        let report = prepare_import(r#"{"courses":[]}"#, &current).unwrap();
        assert_eq!(report.table.period_times, current.period_times);
    }

    #[test]
    fn imports_nexio_share_json_and_converts_weeks_and_times() {
        let text = r#"
        {
          "schedule_name":"Nexio 秋季课表",
          "settings":{"class_start_time":"2026/09/02","total_weeks":20,
            "morning_sections":2,"afternoon_sections":1,"evening_sections":0,
            "pre_class_reminder_minutes":15},
          "times":{"morning":{"1":"08:00-08:45","2":"08:55-09:40"},
            "afternoon":{"1":{"start":"14:00","end":"14:45"}}},
          "courses":[{"name":"数学","location":"A101","teacher":"张老师",
            "dayOfWeek":1,"startSection":1,"endSection":2,
            "startWeek":1,"endWeek":4,"weekType":1,"selectedWeeks":[]}]
        }
        "#;
        let report = prepare_import(text, &Table::default()).unwrap();
        assert!(report.warnings[0].contains("Nexio"));
        assert_eq!(report.table.name, "Nexio 秋季课表");
        assert_eq!(report.table.start_date, "2026-09-02");
        assert_eq!(report.table.period_counts, vec![2, 1, 0]);
        assert_eq!(report.table.period_times[2].start, "14:00");
        assert_eq!(report.table.courses[0].room, "A101");
        assert_eq!(report.table.courses[0].weeks, vec![1, 3]);
        assert_eq!(report.table.settings.reminder_times, vec![15]);
    }

    #[test]
    fn imports_nexio_single_backup_with_time_config() {
        let text = r#"
        {
          "schedule_name":"数字经济3",
          "semester_settings":{"class_start_time":"2026/09/02","total_weeks":16},
          "time_config":{"morningSections":2,"afternoonSections":0,"eveningSections":0,
            "sectionTimes":{"morning_1":"08:00-08:45","morning_2":"08:55-09:40"}},
          "courses":[{"name":"统计学","classroom":"博105","teacher":"张晓薇",
            "dayOfWeek":1,"startSection":1,"endSection":2,"startWeek":1,"endWeek":12,
            "weekType":0,"selectedWeeks":[1,2,4]}]
        }
        "#;
        let report = prepare_import(text, &Table::default()).unwrap();
        assert_eq!(report.table.name, "数字经济3");
        assert_eq!(report.table.total_weeks, 16);
        assert_eq!(report.table.period_times.len(), 2);
        assert_eq!(report.table.courses[0].weeks, vec![1, 2, 4]);
    }
}

#[cfg(test)]
mod device_tests {
    use super::*;
    use crate::state::Download;

    fn downloaded(data: &[u8], chunk: usize) -> Download {
        let mut d = Download::new(data.len() as u32);
        for (i, part) in data.chunks(chunk).enumerate() {
            assert_eq!(d.append(part).unwrap(), (i + 1) * chunk >= data.len());
        }
        d
    }

    #[test]
    fn device_read_loads_name_courses_settings_and_exact_json() {
        let mut remote = Table::default();
        remote.name = "手环上的课表".into();
        remote.duration = 40;
        remote.settings.reminder_minutes = 5;
        remote.settings.reminder_times = vec![5];
        remote.period_times = model::generate_period_times(&remote);
        remote.courses.push(model::Course {
            name: "数学".into(), teacher: "老师".into(), room: "101".into(),
            class_name: String::new(), day: 1, from: 1, to: 2, weeks: vec![1, 3],
        });
        let json = model::export_json(&remote, false);
        let mut s = AppState::default();
        s.table.name = "原来的课表".into();
        s.json_text = "旧文本".into();
        s.form.course_name = "尚未添加的课程".into();
        // Split inside Chinese UTF-8 sequences, just like transport packets.
        load_device_json(&mut s, downloaded(json.as_bytes(), 1)).unwrap();
        assert_eq!(s.table, remote);
        assert_eq!(s.json_text, json);
        assert!(s.form.course_name.is_empty());
        // A legacy device JSON without timing fields must not inherit local timing.
        s.table.duration = 80;
        load_device_json(&mut s, downloaded(br#"{"name":"legacy","courses":[]}"#, 7)).unwrap();
        assert_eq!(s.table.duration, Table::default().duration);
    }

    #[test]
    fn failed_device_read_keeps_table_and_editor() {
        let mut s = AppState::default();
        s.json_text = "preserve text".into();
        let previous = s.table.clone();
        for bytes in [b"invalid".as_slice(), b"[]", b"\xff", b""] {
            assert!(load_device_json(&mut s, downloaded(bytes, 2)).is_err());
            assert_eq!(s.table, previous);
            assert_eq!(s.json_text, "preserve text");
        }
        let mut d = Download::new(10);
        assert!(!d.append(b"{}").unwrap());
        assert!(d.append(b"").is_err());
        assert!(d.append(b"too many bytes").is_err());
        assert_eq!(d.data, b"{}");
        assert!(load_device_json(&mut s, d).is_err());
        assert_eq!(s.table, previous);
    }

    #[test]
    fn renamed_table_is_exported_and_synced() {
        let mut s = AppState::default();
        s.table.start_date = "2026-09-21".into();
        rename_table(&mut s, "  新学期课表  ").unwrap();
        assert_eq!(s.table.name, "新学期课表");
        for json in [model::export_json(&s.table, false), model::device_json(&s.table).unwrap()] {
            assert_eq!(model::parse_json(&json).unwrap().table.name, "新学期课表");
        }
        assert!(rename_table(&mut s, " \n ").is_err());
        assert_eq!(s.table.name, "新学期课表");
    }
}
