# 环间课程表同步 AstroBox 插件

这是一个 AstroBox API Level 4 / WASI 3 插件，主页包含“连接”“课程”“时间设置”三个 Tab。它独立实现课程表 JSON 解析、导出和作息时间推导，并通过环间课程表项目的 TimetableConnect v1 协议写入 `/data/timetable/courses.json`。

API 依据：[AstroBox V4 插件开发文档](https://abox.run/docs/plugin-development/v4)。

## 构建

```sh
./scripts/build_plugin.sh
```

产物位于 `dist/timetable-sync.abp`，同时保留 wasm 和 manifest。需要 Rust 的 `wasm32-wasip2` target、zip 和可用的 AstroBox v4 宿主。

## 数据格式

插件读写 OPPOCourseTable 兼容的 JSON 字段：`name`、`startDate`、`totalWeeks`、`pc`、`ps`、`dt`、`breakMinutes`、`bigBreakMinutes`、`periodTimes`、`courses` 和 `settings`。导入支持常见中英文别名、周次列表/范围/单双周，导出始终写出完整 `periodTimes`。同步前会将空周次展开为完整教学周，并按设备协议限制检查数据，不会静默截断。

导入 JSON 时会自动识别 Nexio Schedule 的分享 JSON 和单课表备份 JSON，并转换为上述格式。支持 `schedule_name`、`semester_settings`、`settings`、`times`、`time_config` 以及 Nexio 课程字段 `dayOfWeek`、`startSection`、`endSection`、`startWeek`、`endWeek`、`weekType`、`selectedWeeks`、`classroom`、`location` 和 `teacher`。Nexio 的 `YYYY/MM/DD` 开课日期会转换为设备使用的 `YYYY-MM-DD`，`pre_class_reminder_minutes` 会转换为插件的单项提醒设置。Nexio 自定义课程时间目前按其节次字段同步，并在导入摘要中提示。

## 来源与实现边界

`plugin/wit/deps` 使用 AstroBox 官方 v4 接口定义。OPPOCourseTable 仅作为字段和作息行为的互操作参考；课程模型和规则在本插件中独立实现，没有复制其源码、资源或示例内容。

同步依赖环间课程表模块端的 TimetableConnect v1（10 Pro / 3.101.043）。连接状态只有收到 HELLO 成功响应后才显示为已连接；写入只有在所有 WRITE ACK 和 COMMIT 成功后才报告完成。

当前已完成源码、单元测试和 ABP 打包验证，尚未在真实手环和 AstroBox 宿主上进行物理连接验证。

## 0.1.1 界面更新

- 三个 Tab 使用透明背景，页面不再铺整块白底。
- 连接页提供 JSON 文本框：粘贴 → 导入文本；导出到文本框会替换已有文本，再点击复制。文件导入/导出仍可使用。
- 作息按上午、下午、晚上分组；用加减按钮修改节数，点击时间修改首节时间。课时和课间每次调整 5 分钟，自动保存并刷新两列节次预览。开课日期可在下方单独设置。
- 新增 `clipboard.read` / `clipboard.write` 权限；宿主拒绝剪贴板访问时会显示错误，仍可手动粘贴和选择文本。

此版本通过 14 项单元测试、WASM 构建及 ABP 内容校验；尚未在 AstroBox 宿主中验证实际渲染与剪贴板交互。

## 0.1.2 手环课表载入与重命名

- 点击“从手环读取”后直接载入 `/data/timetable/courses.json`，更新插件的课程表名称、课程、作息及设置，并把手环原始 JSON 放入文本框。无需选择保存位置或再次导入；仍可通过文件导出另存 JSON。
- 完整接收、关闭读取事务并解析成功后才替换当前课表；数据不完整、编码或 JSON 错误时保留当前数据。
- “课程”页顶部新增“课程表名称 / 修改名称”。保存后自动持久化，导出 JSON 和同步到手环均使用新名称；空名称不会被保存。

已通过 17 项单元测试及 WASM/ABP 构建校验，实际 AstroBox 界面与手环联调待验证。

## 0.1.3 连接提示与名称输入框

- 连接页增加“接收课表”开启提醒和插件连接问题的重试提示。
- “课程”页顶部的课程表名称改为独立输入框，直接编辑后自动保存，导出和同步使用保存的名称。

## 0.1.4 软件名称更新

软件统一命名为“环间课程表”，插件名称更新为“环间课程表同步”，并同步更新主页标题、连接提示和插件元数据。现有课表、用户课表名称及 TimetableConnect 协议保持兼容。

## 0.1.6 Nexio JSON 导入

- 导入文本和 JSON 文件时自动识别 Nexio 分享格式及单课表备份格式。
- 转换课程名称、教师、教室、星期、节次、周次、课表名称、开课日期及节次时间。
- 支持 Nexio 的单双周和稀疏 `selectedWeeks`，不会把单周/双周误当成连续周次。
- 转换后仍经过插件原有的课程数量、节次数量和日期校验。

## 0.1.5 提醒设置

时间设置新增提醒时间、闹钟提醒、倒计时提醒三个入口。提醒时间支持预设多选与自定义，
两项开关独立设置，自动保存并随 JSON 导入、导出、设备读取和同步一起传递。
旧 `reminderMinutes` 单值兼容为一个时间；新数组为 `settings.reminderTimes`，两个开关为
`settings.alarmOn` / `settings.countdownOn`。模块需要更新到 1.0.1。

完整选项由模块写入日程 DB 扩展字段；原生路径目前仅使用一个提前时间，
多次触发、关闭提醒及闹钟/倒计时的原生触发尚未全部适配，不能将同步或入库成功当作已生效。
界面也显示该限制。尚未真机验证。
