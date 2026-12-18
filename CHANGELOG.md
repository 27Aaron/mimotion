# 更新日志

## [4.1.0] - 2026-12-18

### 新增

- 二进制新增 `-h` / `--help` 和 `-V` / `--version` 命令行参数：可在不配置环境变量的情况下查看帮助说明与版本号，传入未知或多余参数时以退出码 `2` 报错提示。

### 变更

- 许可证由 MIT 改为 GPL-3.0-only。

## [4.0.2] - 2026-12-17

### 变更

- 调度器改为非阻塞并发派发，慢请求不再阻塞其他并发槽位或延误下一分钟的任务入队。
- 优化 Cron 匹配与下次执行时间计算、AES-256-GCM 密钥缓存、小米步数请求构造、SQLite 原子限流及账号列表查询（消除 N+1 查询）；精简未使用的前端组件与样式，减小构建产物体积。
- 更新 npm、Cargo 和 Nix 依赖：`jsonwebtoken` 升级至 12，`sqlx` 升级至 0.9，Rust 工具链升级至 1.99。
- Docker 镜像构建跨版本标签复用 GHCR 缓存。

### 修复

- 设置页传入 `null` 时可正确清空 Bark 地址、Telegram Bot Token 和 Chat ID，不再被忽略。
- 管理员重命名后重启不再重新创建默认管理员；删除用户时一并清理其已使用的邀请码，不再使旧邀请码重新生效；删除邀请码改为大小写不敏感的原子操作。
- 统一 Cron 解析逻辑，完整支持用 `7` 表示星期日，并修正前端 Cron 解析与展示的边界问题。
- 为调度器重试与完结增加尝试次数校验，防止过期尝试重复写入日志；任务超时且达到重试上限时正确推进下次执行时间并记录超时日志；写入事务改用 `BEGIN IMMEDIATE` 避免锁冲突。
- 修正小米账号登录识别（不再将含 `+86` 的邮箱误判为手机号）及步数同步错误分类的边界情况。
- 修正历史中国夏令时日期下的控制台时间计算，以及前端接口在异常响应下的错误处理。

### 安全

- 加固 Bark 推送的 SSRF 防护：拦截 IPv4 映射的 IPv6 内网地址，并在发起请求时固定已校验的解析 IP，防止 DNS 重绑定。
- 校验 Telegram Bot Token 格式，并转义 MarkdownV2 保留字符（含反斜杠 `\`）。

## [4.0.1] - 2026-11-29

### 变更

- 在现有版本范围内更新了 npm 和 Cargo 依赖，行为不变。`jsonwebtoken` 仍为 11，`sqlx` 仍为 0.8，Rust 工具链仍为 1.96。

## [4.0.0] - 2026-11-29

### 变更

- **不兼容：** 新建或更新定时任务时，每天会触发多次的 Cron 表达式会被拒绝（`CRON_TOO_FREQUENT`）。已有的这类任务不能再保存或暂停，只能删除。
- 超过 90 天的已完成执行记录会被删除。尚未执行和正在执行的记录会保留。

### 修复

- 任务只在已保存的下次执行时间到期时运行。在目标分钟内新建任务，不会在这一分钟多跑一次。
- 页面加载失败时显示错误，不再表现为空列表或一直转圈。之后刷新失败时，仍保留已经显示的数据。
- 已登录状态下切换页面不再重新拉取会话。收到 HTTP 401 时仍会回到登录页。

## [3.0.3] - 2026-09-23

### 变更

- 切换明暗主题时，从开关位置展开新主题。系统要求减少动态效果时不播放这段动画。

## [3.0.2] - 2026-09-22

### 新增

- 定时任务可以按中国大陆工作日执行，包含法定节假日和周末调休，时区为 Asia/Shanghai。已有任务仍按每周计划运行。内置节假日数据覆盖 2026 年。

### 变更

- 许可证由 WTFPL 改为 MIT。

## [3.0.1] - 2026-09-02

### 修复

- Docker 镜像无法打开 SQLite，并反复重启。数据目录现在归运行用户所有。在 Linux 上，绑定挂载的 `./data` 须允许 uid 10001 写入。
- 关闭了镜像的 provenance 证明，旧版 Docker 可以拉取镜像。

## [3.0.0] - 2026-09-02

### 新增

- GitHub Releases 提供 Linux musl（x86_64、aarch64）和 macOS（x86_64、aarch64）静态二进制。容器镜像仍为多架构。

### 变更

- **不兼容：** Next.js 应用和独立调度 Worker 合并为一个内嵌前端的 Rust 二进制。运行时不再需要 Node.js，也不再读取 `MIMOTION_ROLE`。Web 和调度在同一进程中运行。
- **不兼容：** Docker 数据目录由 `/app/data` 改为 `/var/lib/mimotion`。升级前请把卷挂载和 `DATABASE_URL` 指到新路径。请继续使用原来的 `ENCRYPTION_KEY`，已有的 SQLite 数据库仍可打开。

### 修复

- Telegram 通知保留换行。
- Bark 通知使用自定义图标。

## [2.0.3] - 2026-07-20

### 修复

- 退出和登录跳转停留在当前站点。不再在重定向中暴露内部监听地址，跳转路径也不能被用作开放重定向。

## [2.0.2] - 2026-07-20

### 修复

- 存储的时间戳改为毫秒。原有的秒级时间会就地换算，控制台按 Asia/Shanghai 显示时间。

## [2.0.1] - 2026-07-20

### 新增

- `AUTH_COOKIE_SECURE` 控制登录 Cookie 的 Secure 标记。HTTPS 部署保持开启；只有在可信的明文 HTTP 环境才设为 `false`。

## [2.0.0] - 2026-07-20

### 新增

- 持久化调度 Worker：每个时间槽只入队一次，同一小米账号不会同时执行两次，失败后会重试。
- 启动时自动执行 SQLite 迁移。
- 小米 Token、loginToken、密码和推送配置使用 AES-256-GCM 加密存储。
- Token 过期后，可用已保存的 loginToken 和密码重新登录。
- 打版本标签时发布 `linux/amd64` 和 `linux/arm64` 镜像，并更新 `latest`。
- `MIMOTION_ROLE` 可同时启动 Web 和 Worker（`all`），也可拆成两个进程。

### 变更

- **不兼容：** 移除 `APP_URL` 和 Nix 选项 `services.mimotion.appUrl`。Bark 图标不再依赖该地址。
- **不兼容：** 移除 `ENCRYPTION_KEY_PREVIOUS`。升级必须继续使用原来的 `ENCRYPTION_KEY`，换新密钥将无法读取已有凭据。
- 监听地址改为 `MIMOTION_HOST`。系统的 `HOSTNAME` 不再影响服务绑定到哪里。

### 修复

- 控制台按 Asia/Shanghai 统计今日执行次数。
- Docker 绑定挂载的数据目录可以创建数据库。
- 登录不再跳转到无效地址。

## [1.1.0] - 2026-07-19

### 变更

- SQLite 启用 WAL，并为执行日志添加索引。
- NixOS 和 Home Manager 模块补全配置项，包括 macOS launchd 和外部密钥文件。
- 多架构镜像改为并行构建。

### 修复

- 步数可以再次写入小米运动 / Zepp，上海时区的日期和同步时间一并修正。
- Cron 接受用 `7` 表示星期日。
- Nix 构建包含 standalone 产物，并在运行时 `PATH` 中提供 Node.js。

### 安全

- 收紧认证、资源归属校验、邀请码并发处理和对外推送请求。
- 升级了存在已知漏洞的依赖。

## [1.0.0] - 2026-04-19

### 新增

- 自托管的小米运动 / Zepp 刷步服务，支持多个账号、Cron 定时任务，以及在设定范围内随机写入步数。
- Bark 和 Telegram 通知。
- 邀请码注册和管理员用户列表。
- 中文和英文界面，以及明暗主题。
- Docker Compose、NixOS 模块和 Home Manager 模块。

[4.1.0]: https://github.com/27Aaron/mimotion/compare/v4.0.2...v4.1.0
[4.0.2]: https://github.com/27Aaron/mimotion/compare/v4.0.1...v4.0.2
[4.0.1]: https://github.com/27Aaron/mimotion/compare/v4.0.0...v4.0.1
[4.0.0]: https://github.com/27Aaron/mimotion/compare/v3.0.3...v4.0.0
[3.0.3]: https://github.com/27Aaron/mimotion/compare/v3.0.2...v3.0.3
[3.0.2]: https://github.com/27Aaron/mimotion/compare/v3.0.1...v3.0.2
[3.0.1]: https://github.com/27Aaron/mimotion/compare/v3.0.0...v3.0.1
[3.0.0]: https://github.com/27Aaron/mimotion/compare/v2.0.3...v3.0.0
[2.0.3]: https://github.com/27Aaron/mimotion/compare/v2.0.2...v2.0.3
[2.0.2]: https://github.com/27Aaron/mimotion/compare/v2.0.1...v2.0.2
[2.0.1]: https://github.com/27Aaron/mimotion/compare/v2.0.0...v2.0.1
[2.0.0]: https://github.com/27Aaron/mimotion/compare/v1.1.0...v2.0.0
[1.1.0]: https://github.com/27Aaron/mimotion/compare/v1.0.0...v1.1.0
[1.0.0]: https://github.com/27Aaron/mimotion/releases/tag/v1.0.0
