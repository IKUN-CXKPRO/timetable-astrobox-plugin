# 课程表同步 AstroBox 插件

这是一个 AstroBox API Level 4 / WASI 3 插件，主页包含“连接”“课程”“时间设置”三个 Tab。它独立实现课程表 JSON 解析、导出和作息时间推导，并通过课程表项目的 TimetableConnect v1 协议写入 `/data/timetable/courses.json`。

API 依据：[AstroBox V4 插件开发文档](https://abox.run/docs/plugin-development/v4)。

## 构建

```sh
./scripts/build_plugin.sh
```

产物位于 `dist/timetable-sync.abp`，同时保留 wasm 和 manifest。需要 Rust 的 `wasm32-wasip2` target、zip 和可用的 AstroBox v4 宿主。

## 数据格式

插件读写 OPPOCourseTable 兼容的 JSON 字段：`name`、`startDate`、`totalWeeks`、`pc`、`ps`、`dt`、`breakMinutes`、`bigBreakMinutes`、`periodTimes`、`courses` 和 `settings`。导入支持常见中英文别名、周次列表/范围/单双周，导出始终写出完整 `periodTimes`。同步前会将空周次展开为完整教学周，并按设备协议限制检查数据，不会静默截断。

## 来源与实现边界

`plugin/wit/deps` 使用 AstroBox 官方 v4 接口定义。OPPOCourseTable 仅作为字段和作息行为的互操作参考；课程模型和规则在本插件中独立实现，没有复制其源码、资源或示例内容。

同步依赖课程表模块端的 TimetableConnect v1（10 Pro / 3.101.043）。连接状态只有收到 HELLO 成功响应后才显示为已连接；写入只有在所有 WRITE ACK 和 COMMIT 成功后才报告完成。

当前已完成源码、单元测试和 ABP 打包验证，尚未在真实手环和 AstroBox 宿主上进行物理连接验证。
