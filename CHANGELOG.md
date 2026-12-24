# 版本记录 · Changelog

## 未发布

- 降低服务运行时的 CPU 和显卡占用。运行中的服务改用静态圆点，窗口不再为它不停重绘。启动中的服务仍有动态提示。
- 在 Windows 上，切换到其他软件约 10 秒后，StackDock 自动减少内存占用，窗口内容和日志照常更新，切回来立即恢复正常。
- 在 Windows 上，窗口最小化约 10 秒后界面进入休眠，约 40 秒时已把大部分内存还给系统，还原时立即恢复。服务、通知和托盘菜单不受影响，还原后显示最新状态和日志。
- 切换 Spring Profile 时，来自项目配置的预期端口跟着改成新 Profile 的端口，服务打开那个端口后马上显示就绪。自己填的端口不变。
- 启动失败时直接说明原因：找不到启动命令里的 JAR 时写出文件名，可以当场重新选择；Java 版本太低时写出需要和实际使用的版本，可以一键改用合适的 JDK 并启动。
- 选择 JAR 后显示文件名。JDK 版本太低的提醒移到按钮下方，可以一键改用合适的 JDK。换 JAR 时保留启动命令里已有的参数，同名服务自动用文件名区分。
- JAR 服务的表单不再显示用不到的模块字段。目录太长时显示末尾，能看出是哪个文件夹。
- 空项目里直接提供「扫描目录」和「手动添加」两个按钮。
- 修复下拉列表靠近窗口底部时被挡住的问题，以及在抽屉里按 Esc 关闭列表时连抽屉一起关掉、丢失已填内容的问题。
- 下拉列表、JDK、Profile、分支、构建和更多菜单支持方向键、Home 和 End，选完后焦点回到原来的按钮。
- 修复菜单背景没有模糊效果、与下面的文字叠在一起的问题。
- 启动日志里的命令显示实际参数，不再显示内部占位符。手动停止的服务不再显示退出码。

### English

- Lower CPU and GPU use while services run. Running services now have a still dot, so the window is no longer redrawn all the time for it. Services that are starting keep their animation.
- On Windows, StackDock uses less memory from about 10 seconds after you switch to another program. The window and its logs keep updating, and everything is back to normal as soon as you return.
- On Windows, the page goes to sleep about 10 seconds after the window is minimized. Most of its memory is back with the system after about 40 seconds. It wakes at once when the window is restored. Services, notifications and the tray menu keep working, and the page shows the latest state and logs when it wakes.
- When you switch the Spring profile, an expected port that comes from the project configuration changes to the port of the new profile, so the service shows as ready as soon as it opens that port. A port you entered yourself stays.
- Failed starts name the cause. If the JAR in the start command is missing, its file name is shown and you can choose it again on the spot. If the Java version is too old, the needed and the used version are shown, with one click to use a suitable JDK and start.
- The name of the chosen JAR is shown. The warning about a JDK that is too old is now right below the button, with one click to use a suitable one. Choosing another JAR keeps the options already in the start command, and a service whose name is taken is named after the file.
- The forms of JAR services no longer show the module field, which they do not use. Long folder paths show their end, so you can tell which folder it is.
- An empty project offers "Scan folder" and "Add manually".
- Fixed dropdown lists being cut off near the bottom of the window, and Esc closing the whole drawer, with everything entered in it, instead of only the list.
- Dropdown lists and the JDK, profile, branch, build and more menus support the arrow keys, Home and End. Afterwards the focus returns to the button.
- Fixed the missing blur behind menus, which made their text overlap with what is below.
- The start command in the log shows the actual values instead of internal placeholders. Services you stop yourself no longer show an exit code.

## 0.7.0 · 2026-12-24

- 点击服务页的分支名可以切换本地分支。切换前提示同一仓库中正在运行的服务，可以选择切换后自动重启它们。有未提交的修改时不切换，也不会自动暂存或丢弃修改。
- 启动服务、项目或启动集合前检查预期端口。端口被占用时显示占用的进程，可以结束它再启动、仍然启动或取消。Docker 和系统进程不提供结束选项。
- Spring Profile 可以从下拉列表选择，不用再记名字。列表来自项目的 `application-*.yml`、`.properties` 等配置文件，配置页和新建服务时可以多选，也可以直接输入。服务页顶部可以直接切换，下次启动生效。
- 新建服务时可以直接选择一个 JAR，自动填写名称、目录、启动命令和端口，并列出 JAR 里的 Spring Profile。所选 JDK 版本太低时提前提醒，没有启动入口的依赖包会直接说明。
- 修复预期端口与实际端口不一致时服务一直显示等待、整组启动 60 秒后中止的问题。StackDock 直接查询服务进程监听的端口，持续约 5 秒后按实际端口视为就绪，不要求日志写明端口。
- 端口不一致时，服务页显示两个端口，可以一键把预期端口改为实际端口。服务同时监听多个端口且无法判断时，可以直接选择。预期端口输入框旁说明它的用途。
- 错误的堆栈与错误归为一组：筛选「错误」时能看到完整堆栈，一个错误只计一次。「上一个错误」和「下一个错误」逐个停在每个错误上，不再跳过紧挨着的错误。
- 启动失败的提示写明是哪个程序占用了端口，可以直接处理并重新启动。列表中失败的服务直接显示启动按钮。
- 左下角显示启动进度。整组启动时，项目名称不再被挤掉。
- 通知不再遮住配置页和抽屉里的保存按钮，也不再与启动进度重叠。
- 服务停止或崩溃后，列表中的错误数保持准确，也不再显示已经失效的访问地址。服务最后的输出总是排在退出提示之前。
- 修复新建或导入服务后跳到列表第一个服务的问题，现在会选中新服务。
- 修复默认窗口宽度下分支名被遮住、窄窗口中「更多操作」按钮空白的问题。窗口较窄时，服务页顶部优先显示访问地址、分支名和 Spring Profile，较长的服务名不再折成两行。
- 修复 JAR 文件名带空格时概览页找不到构建产物的问题。
- 日志的行数、空白提示和搜索结果改用更容易看懂的文字，「日志」标签上的数字只表示错误数。内存超过 1 GB 时按 GB 显示。没有修改时「保存配置」不可点，构建命令示例与服务类型一致。

### 升级与限制

v0.6.0 安装版可以直接在应用内更新，便携版请从发布页下载。v0.5.0 及更早版本没有应用内更新，需要手动升级一次。升级前建议备份数据目录。备份可能含敏感配置，请妥善保管。已有的项目、服务和工具链设置保留不变。

只写在 Nacos 等配置中心里的 Spring Profile 无法列出，请直接输入名称。服务运行时，Windows 会占用它的 JAR 文件，重新打包前请先停止服务。

本版本面向 Windows x64、Apple Silicon Mac 和 Intel Mac。Mac 版的新功能只经过自动化测试，尚未在实机上人工检查。Windows 程序未签名。macOS 使用 ad hoc 签名，未经 Apple 公证，首次启动可能受 Gatekeeper 限制。

### English

- Click the branch on the service page to switch to another local branch. StackDock first lists the services running from the same repository and can restart them afterwards. It refuses while there are uncommitted changes and never stashes or discards them.
- StackDock checks the expected ports before starting a service, project or launch set. If a port is taken, it shows the process holding it, and you can end that process first, start anyway or cancel. Docker and system processes are never offered for ending.
- Spring profiles can now be picked from a list instead of typed from memory. It is read from the project's `application-*.yml`, `.properties` and similar files. The configuration and the new service form accept several, or any name you type. The service page switches the profile for the next start.
- A new service can be created by choosing a JAR. Its name, folders, start command and port are filled in, and the Spring profiles inside the JAR are listed. You are warned if the chosen JDK is too old, and told when the JAR is a library that cannot be started.
- Fixed services that kept waiting, and group starts that were aborted after 60 seconds, when the expected port did not match the actual one. StackDock now looks up the ports the service's own processes listen on and treats it as ready after about 5 seconds on another port, whether or not the log mentions it.
- When the ports differ, the service page shows both and can set the expected port to the actual one. If the service listens on several ports and none stands out, you can choose one there. The expected port field now explains what it is for.
- A stack trace now belongs to its error: the Error filter shows the whole trace, and one error counts once. The previous and next error arrows stop at every error instead of skipping those printed right after another.
- When a start fails because of a port, the hint names the program holding it and lets you deal with it and start again. Failed services show their start button in the list.
- The sidebar shows how far a launch has got, and project names are no longer squeezed out while a group starts.
- Notifications no longer cover the save buttons of the Config tab and the drawers, or overlap the launch progress.
- After a service stops or crashes, its error count in the list stays correct and its address is no longer shown. The last output of a service always comes before the note about its exit.
- A service that was just added or imported is now selected, instead of the first one in the list.
- Fixed the branch being cut off at the default window width and the blank "More actions" button in narrow windows. In a narrow window, the top of the service page keeps the address, branch and Spring profile visible, and long service names stay on one line.
- The overview finds the build output of JARs with spaces in their file name.
- Clearer wording for log line counts, empty logs and search results. The number on the Logs tab is now always the number of errors. Memory above 1 GB is shown in GB. Save Config is disabled until something changes, and the build command example matches the service type.

#### Upgrading and platform limitations

Installed copies of v0.6.0 can update in the app. Download the portable build from the release page. v0.5.0 and earlier have no in-app updates and need to be upgraded by hand once. Backing up the data directory first is recommended. Protect the backup as it may contain sensitive settings. Existing projects, services and toolchains are kept.

Spring profiles that exist only in a configuration server such as Nacos cannot be listed, so type their names. Windows locks the JAR of a running service. Stop the service before packaging it again.

This release targets Windows x64, Apple Silicon Macs and Intel Macs. On macOS the new features have only been through automated tests and have not been checked by hand. Windows builds are unsigned. The macOS build uses ad hoc signing without Apple notarization. Gatekeeper may block the first launch.

## 0.6.0 · 2026-12-23

- Windows 可以在系统设置中开启本机 MCP，功能和权限与 macOS 相同。通信使用仅当前用户可访问的命名管道，不监听网络端口。
- 关闭本机 MCP 时，立即断开正在等待结果的 AI 客户端。
- macOS 菜单栏改用单色图标，随菜单栏深浅自动变色。
- 重新绘制 macOS 程序坞图标，去掉厚边框，尺寸与其他应用一致。
- Windows 图标重新绘制，去掉厚边框，托盘和任务栏按屏幕缩放显示对应尺寸，小图标更清晰。
- 托盘和菜单栏菜单列出每个服务及其状态，可以直接启动、停止、重启或在浏览器中打开。超过 12 个服务时按项目分组。
- 菜单顶部显示正在运行和异常的服务数量，内容自动更新，因此去掉「刷新状态」。没有服务运行时，「停止全部服务」不可点。
- macOS 安装镜像不再带 ad hoc 签名，打开 DMG 时通常不会再被拦截。应用未经 Apple 公证，首次启动仍可能需要放行。
- 每天自动检查一次正式版更新，有新版本时在顶栏和托盘菜单提示，可以在设置中关闭。
- 安装版可以在应用内下载并安装更新，完成后自动重新打开。安装前会停止正在运行的服务，需要你确认。便携版仍从发布页下载。

### 升级与限制

v0.5.0 及更早版本没有应用内更新，请从发布页下载 v0.6.0 手动升级一次。升级前请完全退出应用并备份数据目录。备份可能含敏感配置，请妥善保管。已有的项目、服务和工具链设置保留不变。

在 macOS 上，请先把 StackDock 拖入「应用程序」再使用应用内更新，直接从磁盘镜像运行时只能打开发布页。

本版本面向 Windows x64、Apple Silicon Mac 和 Intel Mac。Mac 版在实机上做过基本试用，应用内更新只在 Windows 上实际升级验证过。Windows 程序未签名。macOS 使用 ad hoc 签名，未经 Apple 公证，首次启动可能受 Gatekeeper 限制。

### English

- Local MCP is now available on Windows, with the same features and permissions as on macOS. It uses a named pipe that only the current user can access and opens no network port.
- Turning local MCP off immediately disconnects AI clients that are still waiting for a result.
- The macOS menu bar now uses a single-colour icon that adapts to light and dark menu bars.
- The macOS Dock icon has been redrawn without the thick frame and now matches the size of other apps.
- The Windows icon has been redrawn without the thick frame. The tray and taskbar use a version drawn for the display scale, so small icons are sharper.
- The tray and menu bar menu lists every service with its status, and can start, stop, restart or open it in the browser. More than 12 services are grouped by project.
- The menu starts with the number of running and crashed services. It updates by itself, so Refresh Status is gone. Stop All Services is unavailable when nothing is running.
- The macOS disk image no longer has an ad hoc signature, so opening the DMG should normally not be blocked. The app is not notarized by Apple and may still need to be allowed on first launch.
- StackDock checks for a stable release once a day and shows a new version in the top bar and the tray menu. You can turn this off in Settings.
- Installed copies can download and install an update in the app and reopen afterwards. Running services are stopped first, after you confirm. The portable build is still downloaded from the release page.

#### Upgrading and platform limitations

v0.5.0 and earlier have no in-app updates, so download v0.6.0 from the release page and upgrade by hand once. Quit StackDock completely and back up the data directory first. Protect the backup as it may contain sensitive settings. Existing projects, services and toolchains are kept.

On macOS, move StackDock to Applications before updating in the app. A copy running from the disk image can only open the release page.

This release targets Windows x64, Apple Silicon Macs and Intel Macs. The Mac build has had a basic hands-on check. In-app updates have only been verified with a real upgrade on Windows. Windows builds are unsigned. The macOS build uses ad hoc signing without Apple notarization. Gatekeeper may block the first launch.

## 0.5.0 · 2026-12-22

- 整组启动时，每个服务显示排队中、构建中、等待端口或已就绪及耗时，项目标题显示就绪数量。配置了预期端口的服务在端口监听后才算就绪。
- 服务构建失败、启动失败或异常退出时，提示会写明服务名称并一直保留。点「查看日志」或点列表中的失败服务，直接跳到最可能的出错行。
- 日志成为服务页的第一个标签。启动或重启正在查看的服务会自动切到日志，启动其他服务不切换视图。新增「上一个错误」「下一个错误」按钮，较早的日志因超出上限被清理时会提示。
- 访问地址、运行时长和内存在服务名称下方始终可见。
- 「运行总览」只回答现在有没有问题，列出异常服务、端口冲突、资源占用排名和活动记录，不再重复整份服务列表和资源趋势图。单个服务的趋势在「监控」页查看。
- `Ctrl+K` 可以查找启动集合，用 `Ctrl+Enter` 启动或停止，用 `Shift+Enter` 重启。服务列表支持方向键。
- 主题新增「跟随系统」。设置修改后立即生效，不再需要保存。
- 移除服务和停止全部需要再点一次确认。部分服务运行时，项目可以「启动其余」或停止整组。
- 鼠标移到项目标题上时，启动和停止按钮不再移位，避免误点「编辑项目组」。
- 收起导航的按钮移到顶栏最左侧，快捷键 `Ctrl+B`。项目折叠状态、列表宽度和日志换行设置在重启后保留。
- Python、Node.js 和 Go 可以按项目设置默认版本，也可以为单个服务指定。未指定时使用全局默认。Python 服务未指定时仍优先使用项目自带的 `.venv`。
- 自动探测读取 conda 的环境记录、`.condarc` 中的 `envs_dirs` 和各安装的 `envs` 目录，列出全部环境并以环境名区分。
- 没有配置端口的 Python 脚本和自定义命令，启动后立即显示「运行中」，不再因为没有输出而停在「启动中」（[#3](https://github.com/Venustar-ZL/StackDock/pull/3)，感谢 @R-lmmortal）。
- 日志可以单独选择深色、浅色或跟随系统的主题，隐藏接收时间，或保留脚本原有样式。没有颜色的警告和错误以琥珀色和红色显示（基于 [#4](https://github.com/Venustar-ZL/StackDock/pull/4)，感谢 @R-lmmortal）。
- 日志级别能识别 Loguru 的 `WARNING`、Python 和 Java 的异常行，以及 `[错误]`、`[警告]` 等中文标记。
- macOS 可以在系统设置中开启本机 MCP，让 AI 客户端查看项目、服务状态和日志。启动、停止和重启需要另外授权。默认关闭，不监听网络端口，也不能新增服务或修改启动命令（基于 [#5](https://github.com/Venustar-ZL/StackDock/pull/5)，感谢 @R-lmmortal）。
- 使用 conda 环境启动服务时，会设置 `CONDA_PREFIX`、`CONDA_DEFAULT_ENV` 和完整 `PATH`，加入 `conda env config vars` 保存的变量，并运行环境的 `activate.d` 脚本。
- 导入项目时识别 `environment.yml`，自动选中同名的已登记环境，未登记时给出提示。
- 所选 Python 环境中没有解释器时，服务不会启动，并提示重新选择。
- 配置包保存所选工具链的类型、名称和版本。导入时 conda 环境按名称匹配，不会换成版本相同的其他环境。

### 升级与限制

从 v0.4.0 升级前，请完全退出应用并备份数据目录。备份可能含敏感配置，请妥善保管。首次启动会自动更新数据库，已有的项目、服务和工具链设置保留不变。

conda 的 `activate.d` 脚本在服务环境变量之后运行，可能覆盖同名变量。本机 MCP 目前仅支持 macOS。

本版本面向 Windows x64、Apple Silicon Mac 和 Intel Mac。Mac 版的新界面只经过自动化测试，尚未在实机上人工检查。Windows 程序未签名。macOS 使用 ad hoc 签名，未经 Apple 公证，首次启动可能受 Gatekeeper 限制。

### English

- During a group launch, each service shows whether it is queued, building, waiting for its port or ready, and how long it took. The project title counts the ready services. A service with an expected port counts as ready only once that port is open.
- When a service fails to build, fails to start or crashes, a message names it and stays until closed. "View log", or a click on the failed service, jumps to the most likely cause.
- Logs are now the first tab of a service. Starting or restarting the open service switches to its log; starting another one leaves the view alone. New buttons step to the previous and next error, and a note appears when older lines were dropped to stay within the limit.
- The address, uptime and memory of a service are always visible below its name.
- Overview now only answers whether anything is wrong: failed services, port conflicts, resource usage ranking and activity. The full service list and trend charts are gone from it. Trends of a single service are on its Monitor tab.
- `Ctrl+K` also finds launch sets. `Ctrl+Enter` starts or stops, `Shift+Enter` restarts. Arrow keys move through the service list.
- Added a "System" theme. Settings apply at once, without a save button.
- Removing a service and stopping everything ask for a second click. A partly running project can start the rest or stop as a whole.
- The start and stop buttons of a project no longer move when the pointer reaches its title, which could turn a click on start into "Edit project".
- The button that collapses the navigation moved to the far left of the top bar, with `Ctrl+B` as its shortcut. Collapsed projects, list width and log wrapping are remembered.
- Python, Node.js and Go can be set per project and chosen for a single service; otherwise the global default applies. A Python service without a choice still prefers the project's own `.venv`.
- Detection reads conda's list of environments, `envs_dirs` from `.condarc` and the `envs` directory of each installation, and labels every environment with its name.
- Python scripts and custom commands without a port show as running once launched, instead of staying at "starting" until they print something ([#3](https://github.com/Venustar-ZL/StackDock/pull/3), thanks to @R-lmmortal).
- Logs have their own dark, light or system theme, can hide the receive time and can keep a script's own styling. Warnings and errors without colors appear in amber and red (based on [#4](https://github.com/Venustar-ZL/StackDock/pull/4), thanks to @R-lmmortal).
- Log levels recognize Loguru's `WARNING`, Python and Java exception lines, and Chinese markers such as `[错误]` and `[警告]`.
- On macOS, local MCP can be turned on in Settings so that AI clients can view projects, service status and logs. Starting, stopping and restarting need a separate permission. It is off by default, opens no network port, and cannot add services or edit commands (based on [#5](https://github.com/Venustar-ZL/StackDock/pull/5), thanks to @R-lmmortal).
- Services in a conda environment start with `CONDA_PREFIX`, `CONDA_DEFAULT_ENV`, the full `PATH` and the variables saved by `conda env config vars`, after the environment's `activate.d` scripts have run.
- Importing a project reads `environment.yml` and preselects the registered environment of that name, or says that it is not registered.
- A service does not start when the chosen Python environment has no interpreter, and the message asks for another choice.
- Project bundles store the kind, name and version of the chosen toolchains. Conda environments are matched by name on import, never replaced by another one with the same Python version.

#### Upgrading and platform limitations

Before upgrading from v0.4.0, quit StackDock completely and back up the data directory. Protect the backup as it may contain sensitive settings. The first launch updates the database; existing projects, services and toolchains are kept.

Conda `activate.d` scripts run after the service's own variables are set and can override them. Local MCP is available on macOS only.

This release targets Windows x64, Apple Silicon Macs and Intel Macs. On macOS the new interface has only been through automated tests and has not been checked by hand. Windows builds are unsigned. The macOS build uses ad hoc signing without Apple notarization. Gatekeeper may block the first launch.

## 0.4.0 · 2026-12-22

- 新增 Go 服务类型。扫描 `go.mod` 和 `go.work` 时为每个 `package main` 生成启动项，识别常见框架与端口。迁移、代码生成等一次性命令会列出，但默认不勾选。
- 自动探测本机 Go 工具链，支持编译检查、下载依赖和编译到 `bin/`。源码或依赖变更后提示重启。
- 自动探测会列出 vfox 安装的全部 JDK、Node.js、Python、Go、Maven 和 Gradle 版本，不再只有当前启用的一个。Windows 上新增 fnm、Volta、mise、jabba 和 nvm-windows 自定义目录。uv 安装的 Python 支持 `UV_PYTHON_INSTALL_DIR` 自定义目录。
- `JAVA_HOME` 指向版本管理器的“当前版本”链接时，保存该版本的实际目录，之后切换版本不会改变已保存的工具链。
- 显示项目和服务所在的 Git 分支。运行中的服务显示启动时的分支，目录随后切换分支时会标出。启动日志也会记录分支。
- 结构化日志（`level=info`、`"level":"info"`）按自身级别显示，不再因写入 `stderr` 而归为警告。
- macOS 上优先保存 Homebrew 的稳定路径，升级小版本后已保存的 Go、Node.js 和 JDK 仍然有效。
- 新增 Intel Mac 安装镜像 `StackDock_0.4.0_x64.dmg`。自动探测也会查找 Intel 版 Homebrew 安装的 Miniforge 和 Miniconda。
- 工具链页面的表格不再横向裁切，填写示例随工具链类型和操作系统变化。

### 升级与限制

从 v0.3.0 升级前，请完全退出应用并备份数据目录。备份可能含敏感配置，请妥善保管。

本版本面向 Windows x64、Apple Silicon Mac 和 Intel Mac。Intel 版在 GitHub 的 macOS 26 Intel 机器上完成自动化测试，尚未在 Intel Mac 上人工检查界面。Windows 程序未签名。macOS 使用 ad hoc 签名，未经 Apple 公证，首次启动可能受 Gatekeeper 限制。

### English

- Added Go services. Scanning `go.mod` and `go.work` offers a launch command for each `package main` and detects common frameworks and ports. One-off commands such as migrations and code generators are listed but not preselected.
- Go toolchains are detected automatically. Build actions check compilation, download modules or compile to `bin/`. StackDock suggests a restart when sources or dependencies change.
- Auto-detection lists every JDK, Node.js, Python, Go, Maven and Gradle version installed by vfox instead of only the active one. On Windows it also covers fnm, Volta, mise, jabba and custom nvm-windows directories. Python versions installed by uv are found in a custom `UV_PYTHON_INSTALL_DIR` too.
- When `JAVA_HOME` names a version manager's "active version" link, StackDock saves the version's own directory, so switching versions later does not change the saved toolchain.
- Projects and services show their Git branch. A running service keeps the branch it was started from and flags a later switch in its directory. The launch log records the branch too.
- Structured logs (`level=info`, `"level":"info"`) keep their own level instead of showing as warnings because they were written to `stderr`.
- On macOS, StackDock saves the stable Homebrew path, so saved Go, Node.js and JDK entries survive minor upgrades.
- Added a disk image for Intel Macs, `StackDock_0.4.0_x64.dmg`. Auto-detection also finds Miniforge and Miniconda installed by Homebrew on Intel.
- The Toolchains table no longer clips horizontally, and input examples follow the toolchain type and operating system.

#### Upgrading and platform limitations

Before upgrading from v0.3.0, quit StackDock completely and back up the data directory. Protect the backup as it may contain sensitive settings.

This release targets Windows x64, Apple Silicon Macs and Intel Macs. The Intel build passes automated tests on GitHub macOS 26 Intel machines, but its interface has not been checked by hand on an Intel Mac. Windows builds are unsigned. The macOS build uses ad hoc signing without Apple notarization. Gatekeeper may block the first launch.

## 0.3.0 · 2026-12-20

### 启动与排错

- 在「项目编排 → 启动预检」预览项目或启动集合的启动顺序、依赖和就绪条件。手动运行预检可排查目录、工具链、凭据、端口占用与重复端口。
- 批量启动时显示当前阶段和等待原因。服务异常退出后，可在详情中查看本地诊断建议并定位相关日志。
- 在「运行总览」查看最近检查失败的服务，在「监控」页回看最近 60 次检查、成功率和成功请求的平均延迟。
- 在设置中按需启用本机 HTTP 或 TCP 健康检查和后台系统通知。两项默认关闭。也可手动查询 GitHub 正式版、查看说明并打开发布页。

### 稳定性与数据保护

- 服务自动重试后，重新等待本次运行的就绪信号。依赖在就绪前自行退出时，即使退出码为 0，也会报告启动失败并中止后续阶段。手动停止仍按取消处理。
- 改进 Windows 和 macOS 的进程树清理、并发停止与 PID 校验，减少重复失败提示。改进启动参数转义、工具链路径处理和 Python 虚拟环境识别。
- 导出配置包时，继续检查含 `{{secret:KEY}}` 引用的连接串中是否还有明文密码或令牌。保存凭据元数据失败时，在实际写入的凭据库执行回滚。回滚失败时提示用户核对凭据。
- 改进 SQLite 写入冲突处理。检测到数据库损坏时，隔离原库并新建数据库，活动记录中保留备份文件名。
- 修复符号链接循环、重复扫描、多字节路径导出和超长 GBK 日志截断问题。减少端口扫描对日志读取的影响，修复界面刷新覆盖较新状态的问题。

### 升级与限制

从 v0.2.0 升级前，请完全退出应用并备份数据目录。备份可能含敏感配置，请妥善保管。分享配置包前仍需检查自定义变量和命令中的敏感信息。

本版本面向 Windows x64 和 Apple Silicon Mac。Windows 程序未签名。macOS 使用 ad hoc 签名，未经 Apple 公证，首次启动可能受 Gatekeeper 限制。

### English

#### Startup and diagnostics

- Preview stages, dependencies and readiness checks for a project or launch set. Run Preflight to find missing directories, tools or credentials and detect occupied or duplicate ports.
- Follow batch startup progress and see why a stage is waiting. After a crash, review local diagnostics and jump to the relevant log line.
- Overview highlights services whose latest health check failed. Monitor shows the last 60 checks, their success rate and mean latency for successful checks.
- Enable recurring local HTTP or TCP checks and background notifications independently in Settings. Both default to off. Check GitHub for stable updates on demand, read the notes and open the release page.

#### Reliability and data protection

- Retries require a fresh readiness signal. When a dependency exits before it is ready, even with code 0, StackDock reports a startup failure and stops launching subsequent stages. A manual stop still cancels the batch.
- Improved process cleanup, concurrent stops and PID checks on Windows and macOS. Reduced duplicate failure alerts and improved argument quoting, toolchain paths and Python environment detection.
- Bundle export checks for plaintext passwords and tokens even when a connection string also contains a `{{secret:KEY}}` reference. If saving credential metadata fails, StackDock rolls back the write on the same backend and reports any rollback failure.
- Improved SQLite write contention handling. If StackDock detects database corruption, it quarantines the original file, creates a fresh database and records the backup name in Activity.
- Fixed symlink loops, duplicate scans, multibyte export paths and truncated GBK logs. Port scans now interfere less with log readers. UI refreshes preserve newer state.

#### Upgrading and platform limitations

Before upgrading from v0.2.0, quit StackDock completely and back up the data directory. Protect the backup as it may contain sensitive settings. Review custom variables and commands before sharing a bundle.

This release targets Windows x64 and Apple Silicon Macs. Windows builds are unsigned. The macOS build uses ad hoc signing without Apple notarization. Gatekeeper may block the first launch.

## 0.2.0 · 2026-12-19

本次首次提供 Apple Silicon 版 macOS 安装镜像，继续提供 Windows x64 便携版和安装包。

- 在 macOS 上使用系统菜单、Dock、快捷键和钥匙串，探测本机工具链，查看服务进程、内存和监听端口。
- 重新扫描已有项目，对比新增、变更和缺失的服务。通过 `.stackdock.json` 导出、预览和导入项目配置。
- 通过本机 HTTP 响应和日志匹配判断依赖服务是否就绪。修复界面刷新时抽屉中的编辑内容被重置的问题。

**分发限制**　macOS 版本使用 ad hoc 签名，未经 Apple 公证，Gatekeeper 可能阻止首次打开。Windows 版本未签名。请核对同一发布页中的 `SHA256SUMS.txt`。

### English

This release adds a macOS disk image for Apple Silicon alongside the Windows x64 portable app and installer.

- Use native macOS menus, Dock controls, keyboard shortcuts and Keychain. Detect toolchains and monitor processes, memory and listening ports.
- Rescan existing projects to review added, changed and missing services. Export, preview and import `.stackdock.json` project configurations.
- Check dependency readiness using loopback HTTP responses and log patterns. Drawer edits now survive parent component updates.

The macOS build uses an ad hoc signature and has no Apple notarization. Gatekeeper may block it. Windows builds are unsigned. Check downloads against `SHA256SUMS.txt` from this release.

## 0.1.0 · 2026-12-17

首个公开版本面向 Windows 10/11 x64。提供便携程序、NSIS 安装包、第三方许可和 SHA256 校验和。

- 扫描本机项目，按项目组管理 Node.js、Java 和 Python 服务。支持 Maven、Gradle、可执行 JAR 和 Python 虚拟环境。
- 按服务、项目和全局配置选择工具链。支持服务依赖、启动集合、端口就绪检查和失败重试。
- 通过 Windows Job Object 管理服务进程树。支持实时日志、搜索与导出、资源监控、端口冲突检查和模块拓扑。
- 支持中英文界面、深浅主题、托盘运行、开机自启和静默启动。配置保存在本机，支持系统凭据库及文件降级。

**已知限制**　Windows 构建未签名。部分定制 Gradle 任务由 Gradle 直接运行，停止时可能无法执行优雅关闭钩子。macOS 和 Linux 尚未纳入本次发布验证。

### English

Initial release for Windows 10/11 x64. Includes portable and NSIS builds, third-party notices and SHA256 checksums.

- Discover and run Node.js, Java and Python projects, including Maven and Gradle modules, JARs and virtual environments.
- Select per-service toolchains, configure dependencies, start groups in order and inspect logs, ports, process trees and module relationships.
- Use English or Chinese, light or dark themes, and optional startup in the system tray.

Windows builds are unsigned. Some custom Gradle tasks may skip graceful shutdown. macOS and Linux are outside this release's validation scope.
