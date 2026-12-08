# agy-kit（中文说明）

以**运行时覆盖层**方式为 Windows 上的 **Google Antigravity 桌面应用**增强功能——不改动二进制、不 fork。

这是 [Copilot-kit](https://github.com/chentaoxing/Copilot-kit) 与
[Cline-kit](https://github.com/chentaoxing/Cline-kit) 同一套运行时覆盖层思路的 Antigravity 适配版。
关键差异在宿主：Cline、Copilot 是 **WebView2 / Tauri** 应用（调试端口靠环境变量传入），而 Antigravity 是基于
VS Code 血统的 **Electron 44** 应用，把界面跑在本地 hub `https://127.0.0.1:<动态端口>/` 上。所以本 kit 用原生
Chromium 开关 `--remote-debugging-port` 启动，再通过 Chrome DevTools 协议附着到该页面——思路相同，启动通道、DOM
与框架内部不同。

Antigravity 界面**只有英文、没有语言设置**，而且侧边栏可能隐藏你已注册但没打开的项目。agy-kit 解决这两点，并附带上下文/用量仪表。

> 产品名为 **agy-kit**；crate/磁盘目录与 `%APPDATA%` 状态目录均为小写 `agy-kit`；命令行为 `akit`。

## 功能

`akit feature list` 查看实时开关（默认全开）。

- **界面语言包** —— 只做整串替换，模型名/提供方名/插件名/代码/用户内容都不会被改写。内置
  **zh-CN**（从运行中的真实界面采集并校对，作参考）、**zh-TW**、**ja**、**ko**、**vi**
  （机器辅助核心覆盖，**未经母语者审校**，欢迎订正术语的 PR）。
- **`language-picker`** —— 在 Antigravity 自己的设置页里加一行**界面语言**。点击即时切换整个窗口（无需重启），
  常驻注入器会把选择持久化、重启后仍生效。
- **`sidebar-projects`** —— 让侧边栏的项目分组保持常驻（Cline-kit 招牌功能，移植到 Antigravity 的项目模型）：
  从应用自身 store 读取项目、按应用样式列出，点击走 Antigravity 自己的项目选择器。在没有可靠找到项目列表前，它是
  **有意的空操作**，并且绝不把插件/技能/插件市场登记表误当成项目。
  *v2.38.0 现状：* 已实测为安全空操作——已注册项目列表由主进程持有（`%APPDATA%\Antigravity\app_storage.json` 的
  `projectsOrder`），未暴露到渲染进程 store，所以没有可列出的项目、宁可沉默也不猜。将来某版本把项目发布到 store 后会自动生效。
- **`context-meter`** —— 输入框底栏的**额度用量**读数（`▓▓░░░ 12% 🎯 440 剩余`）。Antigravity 不提供逐轮上下文窗口数字，
  它实时暴露的是账户积分额度——对这个应用而言这才是有意义的“剩余空间”。仪表直接读 Google 自身的 `PlanStatus`
  （`usedPromptCredits` / `availablePromptCredits`，另含 Flow），显示已用百分比与剩余额度；读不到时自动隐藏，绝不编造数字。

## 要求

- Windows 10/11（暂不支持 macOS/Linux，见「局限」）。
- 已安装 Antigravity 桌面应用（针对 **App v2.38.0 与 v2.39.0** 验证）。
- 从源码构建：Rust 1.75+。预编译二进制无需任何运行时。

## 安装

**1. 发布版 zip —— 免安装、不用开终端（推荐）**

从 [Releases](https://github.com/chentaoxing/agy-kit/releases) 下载
`agy-kit-vX.Y.Z-win-x64.zip`，解压到一个**以后不会挪动**的文件夹（快捷方式会指向它），
然后**双击 `install.cmd`**。它会把你的 Antigravity 快捷方式改为带覆盖层启动，并立刻用
覆盖层打开 Antigravity。之后照旧双击打开即可——只是变成你选的语言。同目录还有
`akit.cmd` 和 `uninstall.cmd`。

二进制是自包含的（引擎、功能、词典都编译进去了），所以**不需要 Node 或任何运行时**——
这点比 Cline/Copilot 那两个 Node 宿主更省事。

**2. 从源码**

```
git clone https://github.com/chentaoxing/agy-kit.git
cd agy-kit
cargo build --release        # -> target/release/akit.exe
```

然后跑 `akit install` + `akit start`，或直接用 `install.cmd`（它调用同目录的 `akit.exe`）。

## 用法

```
akit start                  # 带调试端口启动 Antigravity 并附着覆盖层
akit start --restart        # 关闭正在运行的实例后重启，使其获得调试端口
akit stop                   # 停止后台注入器（Antigravity 本身不受影响）
akit status                 # 探测到的路径、调试端口、注入器、可用页面数
akit doctor                 # 直接问运行中的窗口：装着的覆盖层到底是什么
akit locales                # 列出语言及当前生效者
akit locales zh-CN          # 切换（约 4 秒内生效，无需重启）
akit locales none           # 不替换应用自身文字
akit feature list           # 查看功能开关
akit feature disable context-meter            # 关闭某一项（约 4 秒内生效）
akit config --antigravity-path="C:\path\Antigravity.exe"   # 自动探测失败时手动指定
akit config --context-limit=262144            # 给仪表一个上下文上限以显示百分比
akit install                # 把 Antigravity 快捷方式改为「带覆盖层、无黑窗」启动
akit uninstall              # 还原原始快捷方式
```

`akit start` 依次从运行中的进程、卸载注册表、常见安装路径（`%LOCALAPPDATA%\Programs\antigravity\...`）探测
`Antigravity.exe`。若 Antigravity 已在运行但**没有**调试端口，请用 `akit start --restart`——再次普通启动只会把已有
窗口调到前台（Electron 单实例）。

### 选择语言

打开 Antigravity 的**设置**，用 agy-kit 新增的**界面语言**行（每种语言以其文字展示，另有 `English` 表示不改）。
点击即时生效并持久化。终端等价：`akit locales <code>`（如 `zh-CN`，或 `none`）。若后台注入器未运行，点击仍会改变当前
窗口，但该行会提示不会持久化。

## 工作原理

```
akit start
  ├── 以原生 Chromium 开关启动：Antigravity.exe --remote-debugging-port=<随机>（不是环境变量）
  ├── 连接 127.0.0.1 上的 DevTools 端点
  └── 常驻注入器安装 engine.js + 已启用功能（含词典数据）
        └── MutationObserver 维持项目分组，并在启用语言时替换英文文本节点及 placeholder/aria-label/title 属性
```

`Antigravity.exe` 从不被修改：签名、安装目录、自动更新都保持原样。功能代码与语言数据相互独立——可只跑语言、只跑项目，或两者都跑。

## 扩展词典

`assets/dictionaries/zh-CN.json` 形如
`{ version, language, entries: {en: text}, prefixes: [{from,to}], rules: [{pattern,out}] }`。
匹配为空白归一后的整串替换：先精确 `entries`，再锚定 `rules`（支持 `$1..$9`），最后 `prefixes`。**不要**把专有名词或动态内容列为翻译目标。

抓取仍是英文的文字：

```
akit status                                  # 记下调试端口
PORT=<port> node tools/collect-strings.js    # -> 原始英文 UI 文案的 JSON 数组
```

挑出真正的界面标签、翻译、加入词典、把 `version` +1，发 PR。

## 局限

- **仅 Windows。** 启动钩子与快捷方式安装均为 Windows 专用。
- **针对 App v2.38.0 验证。** i18n 引擎、设置内语言行、额度仪表已在运行中的真机上实测通过（汉化能抗 React 重渲染；仪表正确读取 `PlanStatus`）。三项功能锚定 Antigravity 的 React + Zustand DOM（`agy-*` / Tailwind 类）。锚点写得较为保守、漂移时会安全退化为空操作，但 Antigravity 大改版可能让某项功能不再出现——`akit doctor` 会报告每个功能的实时状态。
- **`context-meter` 显示的是账户积分额度、而非上下文窗口百分比**，因为这是 Antigravity 实时暴露的数字（`PlanStatus`）。逐轮上下文读数需要该版本未提供的字段。
- **`sidebar-projects` 在 v2.38.0 上是空操作**——已注册项目列表在主进程（`app_storage.json` 的 `projectsOrder`），未进渲染进程 store，所以覆盖层没有可列出的项目；将来某版本发布到 store 后自动生效，绝不拿插件/技能/插件市场表来猜。
- **原生菜单触达不到。** 系统托盘右键菜单渲染在页面之外，CDP 覆盖层无法本地化，保持英文。
- **需经 kit 启动。** 直接打开 `Antigravity.exe`（或未经重定向的快捷方式）没有可附着的调试端口，得到的是原版 Antigravity。
- **专有名词永不翻译**：Antigravity、模型/提供方/插件名、路径。

## 安全

`akit start` 会在 Antigravity 运行期间于 `127.0.0.1` 打开一个 DevTools 端口；以你身份运行的任意进程都能通过它操作 Antigravity 界面。端口每会话随机、仅限回环、从不设为系统级环境变量。代码只会发往 Antigravity 自身 hub 源提供的页面。词典文件在运行前经过校验（结构、大小、锚定正则、拒绝嵌套量词）。默认安装不产生任何网络请求。详见 [SECURITY.md](SECURITY.md)。

## 卸载

```
akit stop
akit uninstall                    # 还原原始 Antigravity 快捷方式
del /q "%APPDATA%\agy-kit"   # 可选：删除配置、缓存、日志
```

## 与相关项目的关系

- [chentaoxing/Copilot-kit](https://github.com/chentaoxing/Copilot-kit) —— 直接设计母项目（GitHub Copilot 桌面应用的 Rust 运行时覆盖层）。
- [chentaoxing/Cline-kit](https://github.com/chentaoxing/Cline-kit) —— 运行时覆盖层思路的设计母项目，常驻项目侧边栏与上下文仪表的来源。

未复制其代码；针对 Electron + Antigravity 自有 DOM 重新实现。来源与致谢记录于 [NOTICE](NOTICE)。

## 许可

MIT —— 见 [LICENSE](LICENSE)。非官方项目，未附带任何专有代码或素材；英文词典键为应用自身 UI 文案，译文为原创。与 Google 无隶属、认可或从属关系。
