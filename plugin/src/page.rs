use crate::astrobox::psys_host_v4::ui;
use crate::{state::AppState, view::View};

pub fn build(s: &AppState) -> View {
    let tabs = View::new(ui::ElementType::Div, None)
        .prop("role", "tablist")
        .prop("aria-label", "环间课程表页面")
        .row()
        .gap(6)
        .bg("transparent")
        .width_full()
        .child(tab_trigger("连接", "0", s.tab == 0, "tab:0"))
        .child(tab_trigger("课程", "1", s.tab == 1, "tab:1"))
        .child(tab_trigger("时间设置", "2", s.tab == 2, "tab:2"));
    let body = match s.tab {
        0 => connection(s),
        1 => courses(s),
        _ => timing(s),
    };
    View::new(ui::ElementType::ScrollArea, None)
        .column()
        .padding(16)
        .gap(12)
        .bg("transparent")
        .children([
            View::new(ui::ElementType::P, Some("环间课程表同步"))
                .font(24)
                .color("inherit"),
            tabs,
            body,
            View::new(ui::ElementType::P, Some(&s.status))
                .color(if s.error {
                    "#d65353"
                } else {
                    "var(--gray-11, #85858f)"
                })
                .margin_top(8),
        ])
}

fn tab_trigger(label: &str, value: &str, active: bool, event: &str) -> View {
    View::button(label, event)
        .plain()
        .prop("role", "tab")
        .prop("value", value)
        .prop("aria-selected", if active { "true" } else { "false" })
        .bg("transparent")
        .border(0, "transparent")
        .padding(12)
        .radius(8)
        .grow()
        .font(16)
        .color(if active { "#608de0" } else { "inherit" })
}

fn card(title: &str, children: impl IntoIterator<Item = View>) -> View {
    View::new(ui::ElementType::Div, None)
        .column()
        .padding(14)
        .gap(8)
        .radius(12)
        .bg("transparent")
        .child(
            View::new(ui::ElementType::P, Some(title))
                .font(18)
                .color("inherit"),
        )
        .children(children)
}

fn connection(s: &AppState) -> View {
    let devices = s
        .devices
        .iter()
        .enumerate()
        .map(|(i, d)| {
            View::button(&format!("{} · {}", d.name, d.addr), &format!("device:{i}")).width_full()
        })
        .collect::<Vec<_>>();
    let mut children = vec![
        View::text("连接前确保手环点击了“接收课表”按钮，确保开启状态。如果连接出现问题，请重新启用插件后重试。")
            .font(12),
        View::text(if s.connected {
            "● 模块已连接"
        } else {
            "○ 模块未连接"
        })
        .font(18)
        .color(if s.connected { "#087443" } else { "#667085" }),
        View::new(ui::ElementType::Div, None)
            .row()
            .gap(8)
            .child(View::button("刷新设备", "action:devices"))
            .child(
                View::button(
                    if s.connected {
                        "重新连接"
                    } else {
                        "连接模块"
                    },
                    "action:connect",
                )
                .disabled_if(s.selected_addr.is_empty() || s.busy),
            ),
    ];
    children.extend(devices);
    children.push(
        View::new(ui::ElementType::Div, None)
            .row()
            .gap(8)
            .child(View::button("同步到手环", "action:sync").disabled_if(!s.connected || s.busy))
            .child(
                View::button("从手环读取", "action:download").disabled_if(!s.connected || s.busy),
            ),
    );
    children.push(View::text("从手环读取会直接载入课表，替换插件当前的课程、名称和设置。").font(12));
    children.push(card(
        "JSON 文本",
        [
            View::textarea("json:input", &s.json_text, "粘贴或输入课程表 JSON"),
            View::new(ui::ElementType::Grid, None)
                .columns("repeat(2, minmax(0, 1fr))")
                .gap(8)
                .child(View::button("粘贴", "json:paste"))
                .child(View::button("导入文本", "json:import"))
                .child(View::button("导出到文本框", "json:export"))
                .child(View::button("复制", "json:copy")),
            View::text("导出会替换文本框中的内容；导入后可同步到手环。").font(12),
        ],
    ));
    children.push(card(
        "文件操作",
        [View::new(ui::ElementType::Div, None)
            .row()
            .gap(8)
            .child(View::button("导入 JSON 文件", "action:import"))
            .child(View::button("导出 JSON 文件", "action:export"))],
    ));
    card("连接与同步", children)
}

fn courses(s: &AppState) -> View {
    let f = &s.form;
    let fields = View::new(ui::ElementType::Grid, None)
        .columns("repeat(2, minmax(0, 1fr))")
        .gap(8)
        .children([
            View::input("course:name", &f.course_name, "课程名称"),
            View::input("course:teacher", &f.teacher, "教师"),
            View::input("course:room", &f.room, "教室"),
            View::input("course:day", &f.day, "星期 1-7"),
            View::input("course:from", &f.from, "起始节"),
            View::input("course:to", &f.to, "结束节"),
            View::input("course:weeks", &f.weeks, "周次，如 1-8,10 / odd / even"),
        ]);
    let rows = s
        .table
        .courses
        .iter()
        .enumerate()
        .map(|(i, c)| {
            View::new(ui::ElementType::Card, None)
                .row()
                .gap(8)
                .child(
                    View::text(format!("{}  周{} 第{}-{}节", c.name, c.day, c.from, c.to)).grow(),
                )
                .child(View::button("删除", &format!("course:delete:{i}")))
        })
        .collect::<Vec<_>>();
    card(
        "课程",
        [
            View::new(ui::ElementType::Div, None)
                .column().gap(6)
                .child(View::text("课程表名称"))
                .child(View::input("table:name", &s.table.name, "请输入课程表名称").width_full())
                .child(View::text("修改后自动保存").font(12)),
            fields,
            View::button("添加课程", "course:add"),
            View::text(format!("已配置 {} 门课程", s.table.courses.len())),
            View::new(ui::ElementType::Div, None)
                .column()
                .gap(6)
                .children(rows),
        ],
    )
}

const MUTED: &str = "var(--gray-11, #85858f)";
const LINE: &str = "var(--gray-5, rgba(128,128,140,0.20))";
const CONTROL: &str = "var(--gray-4, rgba(128,128,140,0.15))";
const ACCENT: &str = "#608de0";

fn divider() -> View {
    View::new(ui::ElementType::Div, None)
        .height(1)
        .width_full()
        .bg(LINE)
}
fn counter(
    label: &str,
    value: u16,
    suffix: &str,
    minus: &str,
    plus: &str,
    minimum: u16,
    maximum: u16,
) -> View {
    View::new(ui::ElementType::Div, None)
        .row()
        .align_center()
        .gap(8)
        .child(View::text(label).grow().font(16))
        .child(
            View::new(ui::ElementType::Div, None)
                .row()
                .align_center()
                .gap(4)
                .padding(4)
                .radius(16)
                .bg(CONTROL)
                .child(
                    View::button("−", minus)
                        .plain()
                        .width(38)
                        .height(40)
                        .radius(12)
                        .bg(CONTROL)
                        .color("inherit")
                        .font(24)
                        .disabled_if(value <= minimum),
                )
                .child(
                    View::text(format!("{}{}", value, suffix))
                        .font(17)
                        .width(58),
                )
                .child(
                    View::button("+", plus)
                        .plain()
                        .width(38)
                        .height(40)
                        .radius(12)
                        .bg(CONTROL)
                        .color("inherit")
                        .font(24)
                        .disabled_if(value >= maximum),
                ),
        )
}

fn section(label: &str, count: u8, start: &str, index: usize, total: usize) -> View {
    View::new(ui::ElementType::Div, None)
        .column()
        .gap(16)
        .children([
            counter(
                &format!("{}节数", label),
                count as u16,
                " 节",
                &format!("time:count:{index}:-1"),
                &format!("time:count:{index}:1"),
                0,
                if total >= 16 { count as u16 } else { 8 },
            ),
            View::new(ui::ElementType::Div, None)
                .row()
                .align_center()
                .gap(8)
                .child(View::text(format!("{}第一节", label)).grow().font(16))
                .child(
                    View::button(start, &format!("time:start:{index}"))
                        .plain()
                        .font(18)
                        .width(84)
                        .height(48)
                        .radius(16)
                        .border(1, ACCENT)
                        .bg("rgba(70,115,200,0.15)")
                        .color("inherit"),
                ),
            divider(),
        ])
}
fn preference_switch(label:&str,on:bool,id:&str)->View {
    View::new(ui::ElementType::Div,None).row().align_center().padding(16).gap(12)
        .child(View::text(label).grow().font(18))
        .child(View::new(ui::ElementType::Switch,None).prop("checked",if on{"true"}else{"false"}).on(crate::view::On::Change,id))
}
fn preference_entry(label:&str,value:&str,id:&str)->View {
    View::button("",id).plain().row().align_center().width_full().padding(16).radius(20).border(1,LINE).color("inherit")
        .child(View::text(label).grow().font(16)).child(View::text(format!("{}  ›",value)).color(MUTED).font(14))
}
fn reminder_page(s:&AppState)->View {
    let p=&s.table.settings;
    let mut children=vec![View::button("‹ 返回时间设置","pref:back").plain(),View::text(match s.preference_page {1=>"提醒时间",2=>"闹钟提醒",_=>"倒计时提醒"}).font(22)];
    if s.preference_page==1 {
        children.push(preference_switch("提醒",p.reminder_on,"pref:reminder"));
        let mut choices=Vec::new();
        for (minutes,label) in crate::reminders::PRESETS {
            let checked=p.reminder_times.contains(&minutes);
            choices.push(View::button("",&format!("pref:time:{minutes}")).plain().row().align_center().width_full().padding(16).gap(10)
                .prop("role","checkbox").prop("aria-checked",if checked{"true"}else{"false"})
                .color("inherit").child(View::text(label).grow().font(18))
                .child(View::text(if checked{"✓"}else{"○"}).color(if checked{ACCENT}else{MUTED}).font(22)));
        }
        for minutes in p.reminder_times.iter().filter(|n|!crate::reminders::PRESETS.iter().any(|(m,_)|m==*n)) {
            choices.push(preference_entry(&format!("提前 {} 分钟",minutes),"✓ 已选",&format!("pref:time:{minutes}")));
        }
        children.push(View::new(ui::ElementType::Div,None).column().radius(24).bg(CONTROL).children(choices));
        children.push(preference_entry("自定义","分钟数","pref:custom"));
    }else if s.preference_page==2 {children.push(preference_switch("闹钟提醒",p.alarm_on,"pref:alarm"));}
    else{children.push(preference_switch("倒计时提醒",p.countdown_on,"pref:countdown"));}
    children.push(View::text("设置随课表同步并写入日程记录。系统当前只读取一个提前时间；完整多选及开关已保存，尚未全部接入系统触发。").font(12).color(MUTED));
    View::new(ui::ElementType::Div,None).column().gap(16).children(children)
}

fn timing(s: &AppState) -> View {
    if s.preference_page!=0 {return reminder_page(s)}
    let total = s.table.period_counts.iter().map(|n| *n as usize).sum();
    let mut sections = Vec::new();
    for (i, label) in ["上午", "下午", "晚上"].iter().enumerate() {
        sections.push(section(
            label,
            s.table.period_counts.get(i).copied().unwrap_or(0),
            &crate::schedule::time_text(s.table.section_starts.get(i).copied().unwrap_or(0)),
            i,
            total,
        ));
    }
    let periods = s
        .table
        .period_times
        .iter()
        .map(|p| {
            View::new(ui::ElementType::Div, None)
                .row()
                .align_center()
                .gap(8)
                .child(
                    View::text(p.period.to_string())
                        .color(ACCENT)
                        .font(14)
                        .width(16),
                )
                .child(
                    View::text(format!("{}–{}", p.start, p.end))
                        .color(MUTED)
                        .font(13),
                )
        })
        .collect::<Vec<_>>();
    let mut panel = View::new(ui::ElementType::Div, None)
        .column()
        .padding(16)
        .gap(18)
        .radius(24)
        .border(1, LINE)
        .bg("var(--gray-2, rgba(128,128,140,0.05))")
        .child(View::text("作息时间").font(16).color(MUTED))
        .children(sections);
    if !s.table.settings.same_length {
        panel = panel.child(
            View::text("当前使用每节独立时长，调整每节课时将改为统一时长。")
                .font(12)
                .color(MUTED),
        );
    }
    panel = panel.children([
        counter(
            "每节课时",
            s.table.duration,
            " 分",
            "time:duration:-1",
            "time:duration:1",
            20,
            120,
        ),
        divider(),
        counter(
            "课间休息",
            s.table.break_minutes,
            " 分",
            "time:break:-1",
            "time:break:1",
            0,
            45,
        ),
        divider(),
        View::new(ui::ElementType::Div, None)
            .column()
            .gap(4)
            .child(counter(
                "大课间",
                s.table.big_break_minutes,
                " 分",
                "time:big-break:-1",
                "time:big-break:1",
                0,
                60,
            ))
            .child(View::text("每上完 2 节放一次").font(12).color(MUTED)),
        divider(),
        View::text("推算出的节次时间").font(14).color(MUTED),
        View::new(ui::ElementType::Grid, None)
            .columns("repeat(2, minmax(0, 1fr))")
            .gap(14)
            .children(periods),
        View::text("修改后自动保存 · 课时与课间每次调整 5 分钟")
            .font(11)
            .color(MUTED),
    ]);
    View::new(ui::ElementType::Div, None)
        .column()
        .gap(16)
        .children([
            panel,
            preference_entry("提醒时间",&crate::reminders::summary(&s.table.settings),"pref:page:1"),
            preference_entry("闹钟提醒",if s.table.settings.alarm_on{"开"}else{"关"},"pref:page:2"),
            preference_entry("倒计时提醒",if s.table.settings.countdown_on{"开"}else{"关"},"pref:page:3"),
            View::new(ui::ElementType::Div, None)
                .row()
                .align_center()
                .padding(16)
                .gap(8)
                .radius(20)
                .border(1, LINE)
                .child(View::text("开课日期").grow())
                .child(View::button(
                    if s.table.start_date.is_empty() {
                        "设置日期"
                    } else {
                        &s.table.start_date
                    },
                    "time:date",
                )),
        ])
}
