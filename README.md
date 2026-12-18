<div align="center">

<p><img src="frontend/public/icon.svg" width="88" alt="MiMotion" /></p>

### MiMotion

**自托管小米运动 / Zepp 自动刷步服务**

多账号管理 · Cron 定时任务 · 自动重登录 · Rust 单二进制与 Docker

[![Release][badge-release]][link-release]&nbsp;
[![CI][badge-ci]][link-ci]&nbsp;
[![Docker][badge-docker]][link-docker]&nbsp;
[![Rust][badge-rust]][link-rust]&nbsp;
[![License][badge-license]][link-license]

[功能特性](#功能特性) &nbsp;·&nbsp; [快速开始](#快速开始) &nbsp;·&nbsp; [环境配置](#环境配置) &nbsp;·&nbsp; [相关文档](#相关文档) &nbsp;·&nbsp; [更新记录](CHANGELOG.md)

</div>

## 功能特性

- **多账号管理**：集中管理多个 Xiaomi / Zepp 账号，凭据通过 AES-256-GCM 加密保存在本地 SQLite。
- **Cron 定时与随机步数**：按 Cron 表达式定时写入设定范围内的随机步数，支持可配置的并发调度。
- **自动重登录**：Token 过期后自动使用 `loginToken` 与密码重登录，减少人工维护。
- **中国大陆工作日历**：可选工作日模式，自动识别法定节假日与调休补班。
- **推送通知**：支持 Bark 与 Telegram 推送执行结果与异常通知。
- **管理后台与主题**：支持邀请码注册、管理员后台、中英文界面、深浅色模式与持久化执行日志。
- **单二进制部署**：Rust（Axum + Tokio + SQLite）内嵌 React 前端资源，无需独立数据库，提供 Docker 镜像、静态二进制与 Nix 支持。

## 快速开始

### Docker Compose（推荐）

复制环境变量模板：

```bash
cp .env.example .env
```

编辑 `.env`，至少配置以下三项（可用 `openssl rand -hex 32` 生成 64 位十六进制密钥）：

```env
ENCRYPTION_KEY=64位十六进制密钥
JWT_SECRET=64位十六进制密钥
ADMIN_PASSWORD=请设置强密码
```

启动服务：

```bash
docker compose up -d
```

打开 <http://localhost:3000>，使用 `ADMIN_USERNAME`（默认 `admin`）和 `ADMIN_PASSWORD` 登录；数据库和运行数据保存在 `./data`。

> [!IMPORTANT]
> - `ENCRYPTION_KEY` 必须长期妥善保存，更换后数据库中已加密的账号凭据将无法解密。
> - 本地通过 HTTP 访问时需将 `AUTH_COOKIE_SECURE` 设为 `false`；通过 HTTPS 部署时保持为 `true`。

### Docker 直接运行

```bash
docker run -d --name mimotion \
  -p 3000:3000 \
  -v ./data:/var/lib/mimotion \
  -e ENCRYPTION_KEY=<64位十六进制密钥> \
  -e JWT_SECRET=<64位十六进制密钥> \
  -e ADMIN_PASSWORD=<强密码> \
  -e AUTH_COOKIE_SECURE=false \
  ghcr.io/27aaron/mimotion:latest
```

### 预编译二进制与 Nix

- **二进制**：前往 [GitHub Releases][link-release] 下载对应平台压缩包（提供 Linux musl 与 macOS 的 `x86_64` / `arm64` 构建及 `.sha256` 校验文件）。
- **Nix**：支持直接运行或作为 NixOS / Home Manager 模块引入：

```bash
nix run github:27Aaron/mimotion
```

## 环境配置

完整模板见 [`.env.example`](.env.example)：

| 变量 | 默认值 | 说明 |
| --- | --- | --- |
| `DATABASE_URL` | `./data/mimotion.db` | SQLite 数据库路径（容器内为 `/var/lib/mimotion/mimotion.db`） |
| `ENCRYPTION_KEY` | 必填 | 64 位十六进制（32 字节）凭据加密密钥 |
| `JWT_SECRET` | 必填 | 64 位十六进制（32 字节）JWT 签名密钥 |
| `ADMIN_USERNAME` | `admin` | 初始管理员用户名（仅首次初始化生效） |
| `ADMIN_PASSWORD` | 必填 | 初始管理员密码（仅首次初始化生效） |
| `AUTH_COOKIE_SECURE` | `true` | 登录 Cookie 的 `Secure` 标记，本地 HTTP 调试设为 `false` |
| `MIMOTION_HOST` | `0.0.0.0` | Web 服务监听地址 |
| `PORT` | `3000` | Web 服务监听端口 |
| `WORKER_CONCURRENCY` | `3` | 调度器并发执行数 |

## 本地构建与开发

<details>
<summary>展开构建环境与常用命令</summary>

需要 **Node.js 22+** 与 **Rust 1.99+**（仓库提供 `flake.nix`，可直接 `nix develop` 进入开发环境）：

```bash
# 安装前端依赖
npm install

# 构建前端并编译内嵌资源的 Rust 单二进制（产物在 backend/target/release/mimotion）
npm run build:single

# 运行前后端检查（ESLint、TypeScript、Rust fmt / test / clippy）
npm run check
```

</details>

## 相关文档

- [代码架构、目录约定与本地开发](docs/architecture.md)
- [Rust 单二进制构建与运行](docs/rust-single-binary.md)
- [更新记录](CHANGELOG.md)

## 开源协议

本项目基于 [GNU General Public License v3.0](LICENSE) 开源。

[badge-release]: https://img.shields.io/github/v/release/27Aaron/mimotion?style=for-the-badge&logo=github&logoColor=fff&label=release&labelColor=000000&color=D85A30
[badge-ci]:      https://img.shields.io/github/actions/workflow/status/27Aaron/mimotion/check.yml?style=for-the-badge&logo=githubactions&logoColor=fff&label=CI&labelColor=000000
[badge-docker]:  https://img.shields.io/badge/ghcr.io-fff?style=for-the-badge&logo=docker&logoColor=378ADD&label=docker&labelColor=000000&color=378ADD
[badge-rust]:    https://img.shields.io/badge/1.99%2B-fff?style=for-the-badge&logo=rust&logoColor=7F77DD&label=Rust&labelColor=000000&color=7F77DD
[badge-license]: https://img.shields.io/badge/GPL--3.0-fff?style=for-the-badge&logo=opensourceinitiative&logoColor=fff&label=license&labelColor=000000&color=1D9E75

[link-release]:  https://github.com/27Aaron/mimotion/releases
[link-ci]:       https://github.com/27Aaron/mimotion/actions/workflows/check.yml
[link-docker]:   https://github.com/27Aaron/mimotion/pkgs/container/mimotion
[link-rust]:     https://www.rust-lang.org/
[link-license]:  LICENSE
