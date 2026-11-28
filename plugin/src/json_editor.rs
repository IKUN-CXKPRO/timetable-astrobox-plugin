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
