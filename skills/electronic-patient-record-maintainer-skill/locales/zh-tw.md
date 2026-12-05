# 維護 Electronic Patient Record

> 機器翻譯,尚未經母語者審閱。如與英文版 `SKILL.md` 有任何出入,以英文版為準。命令、路徑、設定名稱和程式碼在所有語言中都保持英文。
> 說明:Electronic Patient Record 儲存庫(Rust 比對器、以 PostgreSQL 19 為基礎的 Axum/axa 服務、SvelteKit 3 介面、Swift 和 Kotlin 腳手架、規格、臨床安全危害日誌、治理、發行)的專業維護者工作流程。適用於修改程式碼、規格、tasks.md、移轉、CI 或翻譯,審查變更,準備發行,或選擇下一個待辦事項。執行或使用產品請參見 electronic-patient-record-skill。

編輯之前,請先閱讀根目錄的 `AGENTS.md`,再閱讀你要更動的每個專案的 `AGENTS.md` 和 `spec/index.md`。如果本技能與某個檔案不一致,以該檔案為準,本技能需要修正。這是發行前的腳手架,**不可用於臨床**:
切勿宣稱符合法規、取得認證或經過臨床驗證。儲存庫根目錄下的 `electronic-patient-record-skill/`(附有 `references/`)是一份較早的儲存庫內工作說明。
使用者技能位於 `skills/electronic-patient-record-skill/`。

## 地圖

| 位置 | 內容 |
|---|---|
| `electronic-patient-record-service-with-rust/` | 工作區;`electronic-patient-record-domain/` 存放純規則(不得相依於服務、sqlx、axum、axa 或 tokio);`src/routes.rs` 的 `TABLE` 管控每一條路由;`migrations/*.sql`(沒有 down 檔案) |
| `electronic-patient-record-matcher-with-rust/` | `Patient` 身分 DTO 和比對引擎 |
| `electronic-patient-record-ui-with-svelte/` | SvelteKit 3、後端代理(backend-for-frontend)、Vitest 和 Playwright |
| `...-mobile-app-with-swift/`, `...-with-kotlin/` | 腳手架(`spec/mobile-apps`) |
| `spec/` | 有編號的實體規格(`01`-`19`)加主題目錄;跨專案契約以實體規格為準 |
| `plan.md`, `tasks.md`, `spec/16-open-questions.md` | 研究、正式待辦事項(ID 前綴如 `AS-`, `QA-`, `RF-`, `MP-`)、負責人問題 |
| `governance/`, `operations/`, `agents/`, `scripts/` | 危害日誌和登記冊、執行指南、共用的代理規則、關卡與產生器 |

## 工作規則

1. **規格優先**:一次提交同時包含一處規格修改、一處程式碼修改和一處測試修改(`agents/spec-driven-development.md`,
   `spec/18-change-control.md`)。規格中的空白由維護者裁定;請把裁定寫入規格。
2. **一個事項,一次提交,一次推送**,然後查看 CI。只暫存點名的檔案,絕不使用 `git add -A`。
3. **明確說明哪些沒有建置或驗證**,寫入每一則 `CHANGELOG.md` 記錄(根目錄和各專案)。絕不為了通過而削弱防護或普查測試。
4. **臨床風險**:如果一項變更可能改變臨床醫師所見、所決定、所簽署或所收到的提醒(不確定時,視為「會」),
   請在同一次提交中更新 `governance/clinical-safety/hazard-log.csv`(用 csv 模組編輯)。沒有此更新的
   `clinical-impact` PR 在 CI 中會失敗。**絕不要把危害設為 `accepted` 或 `closed`**:只有臨床安全官可以這樣做。
5. 絕不放寬比對器的拒絕,絕不為臨床資料新增刪除路徑,絕不把缺漏的值顯示為零。
6. 翻譯在經過審閱之前都是機器翻譯;絕不宣稱某份翻譯已經審閱。
7. 在說明、指令稿和 CI 中使用 Podman,絕不使用 Docker(`Containerfile`, `.containerignore`;`.dockerignore` 是符號連結,請保留)。

## 常見陷阱

- 絕不要新增 `/api/v1`:版本控制透過 `Accepts-version` 標頭。
- 新的端點需要在 `src/routes.rs` 中新增一列 `TABLE`;請審慎選擇資源和動作,不要在
  `policy.rs` 中放寬某個角色。載入記錄的處理函式要呼叫 `policy::evaluate`,履行其義務並記錄稽核(`audit::append`)。
- 任何移轉都不得新增刪除路徑;`audit_events` 帶有拒絕 UPDATE/DELETE/TRUNCATE 的觸發器。
- 執行檔需要在服務的 `Cargo.toml` 中有明確的 `[[bin]]` 項目。`axum-test` 必須與 `axa` 使用的副本一致。
- SvelteKit 3:在 `src/env.ts` 中用 `defineEnvVars` 宣告環境變數,從 `$app/env/private` 讀取;使用 `style:` 指令,
  絕不使用內嵌 `style=""`(CSP)。TypeScript 7 會使 SvelteKit 3.1 的 `svelte-kit sync` 出錯。
- 受檢算術是一條規則(`spec/rust-checked-arithmetic`, `scripts/check-checked-arithmetic.py`)。
- 請求本機服務時使用 `127.0.0.1`,而不是 `localhost`。

## 關卡

`sh scripts/ci-local.sh --fast` 執行不需要資料庫的關卡;`--full` 執行全部,並給出結果表
(`spec/local-ci.md`)。每個複本執行一次 `sh scripts/install-hooks.sh`,安裝 `.githooks/pre-commit` 和 `pre-push`。手動執行:

```sh
# matcher and service
cargo fmt --all --check && cargo clippy --workspace --all-targets --all-features -- -D warnings && cargo test --workspace
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --document-private-items --workspace
# database tests (override busy ports)
TEST_DB_PORT=5543 TEST_REDIS_PORT=6390 podman compose -f electronic-patient-record-service-with-rust/compose.test.yaml up -d --wait
# UI
cd electronic-patient-record-ui-with-svelte && pnpm run lint && pnpm run check && pnpm run check:tests && pnpm exec vitest run && PW_PORT=4183 CI=true pnpm exec playwright test
# docs and generated files, from the root
python3 scripts/check-links.py . && sh scripts/generate-status.sh --check && python3 scripts/generate-llms.py --check && python3 scripts/generate-schema-map.py --check
make test-coverage        # cargo-llvm-cov; floors: matcher 95 percent, service 50 percent of lines
```

在相應的修改之後重新產生:`sh scripts/generate-status.sh`(新增了測試、勾選了任務),
`python3 scripts/generate-llms.py`(新增或移動了文件),`generate-schema-map.py`(移轉新增了資料表),
`generate-requirements-trace.py`(功能需求或 `governance/requirements-trace.csv`),`generate-measures.py`
(新增了危害或修改了 `measures.csv`)。修改路由或移轉時,請真正啟動服務。

## CI 與發行

- `.github/workflows/ci.yml`:工作包括 matcher, api, api-db, fhir-validator, msrv, deny, ui, docs, performance,
  hazard-log, hazard-signoff, container, coverage, codeql, pnpm-audit, secrets, mobile-swift, mobile-kotlin;`ci-ok` 負責彙總。
- 發行就是一個標籤 `vX.Y.Z`(`.github/workflows/release.yml`):它驗證標籤與 API crate 的版本一致
  (比對器和介面各自獨立版本),向 GHCR 推送映像檔並建置 CycloneDX SBOM。發行說明來自
  `CHANGELOG.md`(`scripts/release-notes.sh`)。專案尚未到 1.0,次要版本之間可能更改 API。
- 一併更新 `rust-toolchain.toml` 和版本註解;相依套件升級是一次提交,並附帶其關卡。
  打標籤前,請在帶標籤的提交上檢查 `gh run list`;絕不移動或重用標籤。

## 治理與工作管理

單一維護者(`GOVERNANCE.md`, `MAINTAINERS.md`):由規格決定;維護者裁定規格中的空白;AI
不合併、不決定規格問題、不削弱測試(`AI_STATEMENT.md`)。從 `tasks.md` 中挑選事項,只有在寫明已完成和未完成的內容後才勾選;
研究寫入 `plan.md`;經驗教訓寫入 `spec/lessons/`。安全:`SECURITY.md`;隱私:
`governance/dpia.md`, `personal-data-inventory.csv`。在說「完成」之前,請說明你執行了哪些關卡,哪些沒有執行
(CI、資料庫測試套件、Playwright、行動應用程式建置),以及這次變更無法證明什麼。除非被要求,否則不要推送或打標籤。

## 其他語言

本技能還有另外 20 種語言版本,位於本檔案旁邊的 `locales/<locale>.md` 中:`ar-001 bn-001 cy-001 da-001 de-001 es-001 fr-001 hi-001 id-001 it-001 ja-001 ko-001 nl-001 pt-001 pt-pt ru-001 sv-001 sw-001 ur-001 vi-001 zh-001 zh-tw`。
地區性語言環境讀取其語言的 `-001` 檔案(`es-mx` 讀取 `es-001`),但 `pt-pt` 和 `zh-tw` 有各自的檔案。如果對方用其中某種語言與你交流,請同時閱讀相應的檔案。這些翻譯是**機器翻譯,尚未經母語者審閱**;如有出入,以英文原文為準。命令、路徑、設定名稱和程式碼在每種語言中都保持英文。
