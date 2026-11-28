use crate::{state::AppState,view::View};
use crate::astrobox::psys_host_v4::ui;

pub fn build(s:&AppState)->View{
 let tabs=View::new(ui::ElementType::TabsRoot,None).width_full().child(View::new(ui::ElementType::TabsList,None).row().gap(6).child(View::new(ui::ElementType::TabsTrigger,Some("连接")).prop("value","0").prop("active",if s.tab==0{"true"}else{"false"}).on(crate::view::On::Click,"tab:0")).child(View::new(ui::ElementType::TabsTrigger,Some("课程")).prop("value","1").prop("active",if s.tab==1{"true"}else{"false"}).on(crate::view::On::Click,"tab:1")).child(View::new(ui::ElementType::TabsTrigger,Some("时间设置")).prop("value","2").prop("active",if s.tab==2{"true"}else{"false"}).on(crate::view::On::Click,"tab:2")));
 let body=match s.tab{0=>connection(s),1=>courses(s),_=>timing(s)};
 View::new(ui::ElementType::ScrollArea,None).column().padding(16).gap(12).children([View::new(ui::ElementType::P,Some("课程表同步")).font(24).color("#17324d"),tabs,body,View::new(ui::ElementType::P,Some(&s.status)).color(if s.error{"#b42318"}else{"#52606d"}).margin_top(8)])
}
fn card(title:&str,children:impl IntoIterator<Item=View>)->View{View::new(ui::ElementType::Card,None).column().padding(14).gap(8).radius(12).bg("#f7fafc").child(View::new(ui::ElementType::P,Some(title)).font(18).color("#17324d")).children(children)}
fn connection(s:&AppState)->View{
 let devices=s.devices.iter().enumerate().map(|(i,d)|View::button(&format!("{} · {}",d.name,d.addr),&format!("device:{i}")).width_full()).collect::<Vec<_>>();
 let mut children=vec![View::text(if s.connected{"● 模块已连接"}else{"○ 模块未连接"}).font(18).color(if s.connected{"#087443"}else{"#667085"}),View::button("刷新设备","action:devices"),View::button(if s.connected{"重新连接"}else{"连接模块"},"action:connect").disabled_if(s.selected_addr.is_empty()||s.busy)];
 children.extend(devices);children.extend([View::button("同步到手环","action:sync").disabled_if(!s.connected||s.busy),View::button("从手环读取","action:download").disabled_if(!s.connected||s.busy),View::button("导入 JSON","action:import"),View::button("导出 JSON","action:export")]);card("连接与同步",children)
}
fn courses(s:&AppState)->View{
 let f=&s.form;let fields=View::new(ui::ElementType::Grid,None).prop("columns","2").gap(8).children([View::input("course:name",&f.course_name,"课程名称"),View::input("course:teacher",&f.teacher,"教师"),View::input("course:room",&f.room,"教室"),View::input("course:day",&f.day,"星期 1-7"),View::input("course:from",&f.from,"起始节"),View::input("course:to",&f.to,"结束节"),View::input("course:weeks",&f.weeks,"周次，如 1-8,10")]);
 let mut rows=Vec::new();for(i,c)in s.table.courses.iter().enumerate(){rows.push(View::new(ui::ElementType::Card,None).row().gap(8).child(View::text(format!("{}  周{} 第{}-{}节",c.name,c.day,c.from,c.to)).grow()).child(View::button("删除",&format!("course:delete:{i}"))));}
 card("课程",[fields,View::button("添加课程","course:add"),View::text(format!("已配置 {} 门课程",s.table.courses.len())),View::new(ui::ElementType::Div,None).column().gap(6).children(rows)])
}
fn timing(s:&AppState)->View{
 let f=&s.form;card("时间设置",[View::text("三段分别从自己的首节时间开始；段内第1、3节后为小课间，第2、4节后为大课间。"),View::input("time:start-date",&f.start_date,"开课日期 YYYY-MM-DD"),View::input("time:counts",&f.period_counts,"节数，如 4,4,0"),View::input("time:starts",&f.section_starts,"首节时间，如 08:00,14:00,19:00"),View::input("time:duration",&f.duration,"每节时长（分钟）"),View::input("time:break",&f.small_break,"小课间（分钟）"),View::input("time:big-break",&f.big_break,"大课间（分钟）"),View::button("应用作息","time:apply"),View::text(format!("当前共 {} 节",s.table.period_times.len())),View::new(ui::ElementType::Div,None).column().gap(4).children(s.table.period_times.iter().map(|p|View::text(format!("第{}节  {} - {}",p.period,p.start,p.end))))])
}
