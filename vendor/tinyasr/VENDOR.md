# tinyasr（vendored）

上游仓库：https://github.com/dkaraush/tinyasr
快照 commit：`c2e03f26442a`（2026-12-29）
许可证：Apache-2.0，见同目录 `LICENSE`（上游原文，无 NOTICE 文件）

引入方式：逐文件下载源码（`Cargo.toml`、`src/**`、`include/**`、`LICENSE`），
未做任何改动，未引入上游的 `models/` 目录（模型约 2.8 GiB，按单文件另行下载，
见仓库根 `scripts/download-models.*`）。

如需同步上游：重新逐文件下载覆盖本目录，并更新此处 commit 记录。
