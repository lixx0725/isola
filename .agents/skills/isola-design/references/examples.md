# 参照与实例

## 恢复旧体验

1. 从用户标明的旧图提取信息次序、边缘留白、点击目标和停留位置。辨认 Windows 缩放，不照抄截图物理像素。
2. 查看 lixx0725/isola 的 archive/pre-rebuild 分支。可以用 GitHub 按 ref 读取文件，或在本地已有归档引用时用 git show。先查渲染，再查事件、动效和数据解析。例如旧天气在 crates/isola-ui/src/features/weather/ 的 panel.rs、chart.rs 与 mod.rs。
3. 对照主线给出保留、调整、延期三组结论。归档缺失时指出不确定的交互。不要合并旧分支、覆盖主线或恢复旧的全局耦合。
4. 对比同一数据、同一缩放的首帧和终态。验收悬停、退出、滚动、键盘、数据刷新和减少动效。

## 三个基线

- 天气。实况左对齐图标和温度，小时行与雨雪柱图共用空间。日预报一屏七行，统一坐标映射，悬停日期原位替换。警报的收起、未读、到期分开判断。避免固定四列把小时挤成两排。
- 时间。秒表初始读数需要自然的基线。首次记次后分段、累计值各占一列。记次按钮的名称和位置保持可预测。聚焦计时与外部通知有不同生命周期。闹钟编辑页可以暂时独占正文。
- 日历。固定六行，年月原位编辑，左右导航不漂移。底栏公历、农历、事项从左排开，缺失提示靠右。点公历复制 ISO 日期，反馈不移动相邻字段。

## 设计来源的用法

按任务查阅 Apple Human Interface Guidelines 的 Live Activities、Widgets、Popovers、Motion 和 Accessibility，参考 WWDC 的图表设计方法。提取可扫读、信息递进、上下文连续和非颜色提示，保留 Windows 键盘行为和 Isola 自有图形。不要引入外部字体、图标或平台材质依赖。

借鉴 impeccable 的层级审查、frontend-design 的识别度、design-taste-frontend 的间距检查、ui-ux-pro-max 的状态覆盖、vercel-composition-patterns 的组合思路。项目可独立执行本规范。遇到网页特有的断点、营销布局和动画建议时按桌面任务重新判断。
