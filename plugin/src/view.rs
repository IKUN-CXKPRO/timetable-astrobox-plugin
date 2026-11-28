use crate::astrobox::psys_host_v4::ui;

#[derive(Clone, Copy)]
pub enum On {
    Click,
    Change,
    Input,
}
pub struct View {
    kind: ui::ElementType,
    content: Option<String>,
    props: Vec<(String, String)>,
    styles: Vec<Style>,
    events: Vec<(On, String)>,
    children: Vec<View>,
}
enum Style {
    Flex,
    Row,
    Column,
    Gap(u32),
    Padding(u32),
    MarginTop(u32),
    AlignCenter,
    Plain,
    Width(u32),
    Height(u32),
    Columns(String),
    Border(u32, String),
    Bg(String),
    Color(String),
    FontSize(u32),
    WidthFull,
    Radius(u32),
    Grow,
    Disabled,
}
impl View {
    pub fn new(kind: ui::ElementType, content: Option<&str>) -> Self {
        Self {
            kind,
            content: content.map(str::to_owned),
            props: vec![],
            styles: vec![],
            events: vec![],
            children: vec![],
        }
    }
    pub fn text(s: impl Into<String>) -> Self {
        Self::new(ui::ElementType::P, Some(&s.into()))
    }
    pub fn button(s: &str, id: &str) -> Self {
        Self::new(ui::ElementType::Button, Some(s))
            .prop("size", "2")
            .on(On::Click, id)
    }
    pub fn input(id: &str, value: &str, placeholder: &str) -> Self {
        Self::new(ui::ElementType::Input, None)
            .prop("id", id)
            .prop("value", value)
            .prop("placeholder", placeholder)
            .on(On::Change, id)
    }
    pub fn textarea(id: &str, value: &str, placeholder: &str) -> Self {
        Self::new(ui::ElementType::Textarea, None)
            .prop("id", id)
            .prop("value", value)
            .prop("placeholder", placeholder)
            .prop("rows", "12")
            .on(On::Input, id)
            .on(On::Change, id)
            .width_full()
    }
    pub fn prop(mut self, k: &str, v: &str) -> Self {
        self.props.push((k.into(), v.into()));
        self
    }
    pub fn on(mut self, e: On, id: &str) -> Self {
        self.events.push((e, id.into()));
        self
    }
    pub fn child(mut self, v: View) -> Self {
        self.children.push(v);
        self
    }
    pub fn children(mut self, vs: impl IntoIterator<Item = View>) -> Self {
        self.children.extend(vs);
        self
    }
    pub fn row(self) -> Self {
        self.style(Style::Flex).style(Style::Row)
    }
    pub fn column(self) -> Self {
        self.style(Style::Flex).style(Style::Column)
    }
    pub fn gap(self, n: u32) -> Self {
        self.style(Style::Gap(n))
    }
    pub fn padding(self, n: u32) -> Self {
        self.style(Style::Padding(n))
    }
    pub fn margin_top(self, n: u32) -> Self {
        self.style(Style::MarginTop(n))
    }
    pub fn bg(self, s: &str) -> Self {
        self.style(Style::Bg(s.into()))
    }
    pub fn color(self, s: &str) -> Self {
        self.style(Style::Color(s.into()))
    }
    pub fn font(self, n: u32) -> Self {
        self.style(Style::FontSize(n))
    }
    pub fn width_full(self) -> Self {
        self.style(Style::WidthFull)
    }
    pub fn radius(self, n: u32) -> Self {
        self.style(Style::Radius(n))
    }
    pub fn grow(self) -> Self {
        self.style(Style::Grow)
    }
    pub fn disabled_if(self, b: bool) -> Self {
        if b { self.style(Style::Disabled) } else { self }
    }
    pub fn align_center(self) -> Self {
        self.style(Style::AlignCenter)
    }
    pub fn plain(self) -> Self {
        self.style(Style::Plain)
    }
    pub fn width(self, n: u32) -> Self {
        self.style(Style::Width(n))
    }
    pub fn height(self, n: u32) -> Self {
        self.style(Style::Height(n))
    }
    pub fn columns(self, c: &str) -> Self {
        self.style(Style::Columns(c.into()))
    }
    pub fn border(self, n: u32, c: &str) -> Self {
        self.style(Style::Border(n, c.into()))
    }
    fn style(mut self, s: Style) -> Self {
        self.styles.push(s);
        self
    }
    pub fn into_element(self) -> ui::Element {
        let mut e = ui::Element::new(self.kind, self.content.as_deref());
        for (k, v) in self.props {
            e = e.prop(&k, &v)
        }
        for s in self.styles {
            e = match s {
                Style::Flex => e.flex(),
                Style::Row => e.flex_direction(ui::FlexDirection::Row),
                Style::Column => e.flex_direction(ui::FlexDirection::Column),
                Style::Gap(n) => e.gap(n),
                Style::Padding(n) => e.padding(n),
                Style::MarginTop(n) => e.margin_top(n),
                Style::AlignCenter => e.align_center(),
                Style::Plain => e.without_default_styles(),
                Style::Width(n) => e.width(n),
                Style::Height(n) => e.height(n),
                Style::Columns(c) => e.grid_template_columns(&c),
                Style::Border(n, c) => e.border(n, &c),
                Style::Bg(c) => e.bg(&c),
                Style::Color(c) => e.text_color(&c),
                Style::FontSize(n) => e.size(n),
                Style::WidthFull => e.width_full(),
                Style::Radius(n) => e.radius(n),
                Style::Grow => e.flex_grow(1.0),
                Style::Disabled => e.disabled(),
            }
        }
        for (ev, id) in self.events {
            e = e.on(
                match ev {
                    On::Click => ui::Event::Click,
                    On::Change => ui::Event::Change,
                    On::Input => ui::Event::Input,
                },
                &id,
            )
        }
        for c in self.children {
            e = e.child(c.into_element())
        }
        e
    }
}
