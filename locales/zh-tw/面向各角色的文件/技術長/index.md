# 致技術長

**視角：** 它構建得好嗎？我的團隊能否安全地修改它？我怎麼知道？

## 您能得到什麼

| 關注點 | 現有內容 | 閱讀 |
| --- | --- | --- |
| 技術棧 | API 使用 Rust、Axum（axa、）和 PostgreSQL 19；客戶端使用 SvelteKit 2、Svelte 5 和 TypeScript | [architecture.md](../../../../spec/architecture.md) |
| 設計規則 | 純核心：規則不依賴資料庫和時鐘，經過詳盡測試，然後才接入控制器 | [AGENTS/backend-rust.md](../../../../AGENTS/backend-rust.md) |
| 規範優先 | 一次變更包括需求、決定、任務、程式碼和測試，一併提交；每條任務記錄都寫明**未**驗證的內容 | [AGENTS/spec-driven-delivery.md](../../../../AGENTS/spec-driven-delivery.md) |
| 測試 | 針對規則的單元測試、依託資料庫的請求測試、開啟登入後執行的強制執行測試、前端單元測試和瀏覽器測試。變異檢查：故意破壞程式碼，確認有測試失敗 | [testing.md](../../../../spec/testing.md) |
| 數量 | 由檔案生成，絕不手工複製 | [implementation-status.md](../../../../spec/implementation-status.md) |
| 供應鏈 | 用 `cargo deny` 檢查許可證和禁用項、固定版本的共享 crate、釋出時附軟體物料清單 | [production-readiness.md](../../../../spec/production-readiness.md) |
| API 契約 | OpenAPI，以及一項測試：若有已註冊的路由未被記錄則失敗 | [workforce-planning-management-service-with-rust/AGENTS.md](../../../../workforce-planning-management-service-with-rust/AGENTS.md) |
| 訪問控制 | 策略只按操作作決定；處理程式和一張分類的路由表決定“需要知道”，原始碼掃描會在出現未分類的讀取路由時失敗 | [auth.md](../../../../spec/auth.md) |
| 效能 | [BENCHMARKS.md](../../../../BENCHMARKS.md) 記錄了已測量的內容；已建立分散式負載測試框架 | [readiness-assessment.md](../../../../spec/readiness-assessment.md) |

## 如何參與貢獻

請先閱讀 [AGENTS.md](../../../../AGENTS.md)：五條規則，然後是按任務劃分的導航。

<Footer>

> 本譯文由 AI 撰寫，尚未經母語人士審校。若與英文版有出入，以英文版（`locales/en-001/for/`）為準。
