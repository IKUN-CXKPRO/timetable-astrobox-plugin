use crate::{
    model::{self, ImportReport, Table},
    state::AppState,
};
use serde_json::Value;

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
    let mut report = model::parse_json(&value.to_string())?;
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
