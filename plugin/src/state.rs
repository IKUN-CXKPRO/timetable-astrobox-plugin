use crate::model::Table;
use std::sync::Mutex;

#[derive(Clone, Default)]
pub struct Device {
    pub name: String,
    pub addr: String,
}
#[derive(Clone)]
pub struct AppState {
    pub root: Option<String>,
    pub tab: u8,
    pub table: Table,
    pub devices: Vec<Device>,
    pub selected_addr: String,
    pub connected: bool,
    pub busy: bool,
    pub status: String,
    pub error: bool,
    pub pending: Option<(u8, u16)>,
    pub prefix: u32,
    pub next_req: u16,
    pub chunk: usize,
    pub upload: Option<Upload>,
    pub download: Option<Download>,
    pub json_text: String,
    pub form: Form,
}
#[derive(Clone, Default)]
pub struct Form {
    pub course_name: String,
    pub teacher: String,
    pub room: String,
    pub day: String,
    pub from: String,
    pub to: String,
    pub weeks: String,
}
#[derive(Clone)]
pub struct Upload {
    pub data: Vec<u8>,
    pub offset: usize,
    pub crc: u32,
}
#[derive(Clone)]
pub struct Download {
    pub session_id: u64,
    pub size: u32,
    pub offset: u32,
}
impl Default for AppState {
    fn default() -> Self {
        let t = Table::default();
        Self {
            root: None,
            tab: 0,
            table: t,
            devices: vec![],
            selected_addr: String::new(),
            connected: false,
            busy: false,
            status: "请选择设备并连接课程表模块".into(),
            error: false,
            pending: None,
            prefix: 0,
            next_req: 1,
            chunk: 2048,
            upload: None,
            download: None,
            json_text: String::new(),
            form: Form::default(),
        }
    }
}
static STATE: Mutex<Option<AppState>> = Mutex::new(None);
pub fn with<T>(f: impl FnOnce(&mut AppState) -> T) -> T {
    let mut g = STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(AppState::default))
}
pub fn snapshot() -> AppState {
    with(|s| s.clone())
}
pub fn status(s: impl Into<String>, error: bool) {
    with(|x| {
        x.status = s.into();
        x.error = error;
    })
}
