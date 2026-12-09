# TokenTray 구현 경과

`SPEC.md`의 5단계 마일스톤을 순서대로 진행하며, Phase가 끝날 때마다 완료 내역과 다음 세션 인계 사항을 이 파일에 기록합니다.

## 2026-12-09 다중 에이전트 분석

- 대시보드에서 전체 또는 개별 에이전트의 사용량을 조회한다. 날짜·모델 필터가 에이전트 소계, 차트, Excel에 함께 적용된다. 설정에서 에이전트별 경로를 바꿀 수 있다. agy의 원본 카운터는 별도 표로 제공한다.
- macOS Tauri에서 손상된 OpenCode DB 옆에 둔 Codex 150토큰과 Claude Code 125토큰을 합산해 275토큰을 확인했다. Excel 세 파일을 열어 전체·Codex 모델 필터·agy의 합계, 원본 카운터, 미측정 비용의 빈 셀을 대조했다.
- 로컬 로그를 독립적으로 다시 합산해 Codex·Claude Code 요청 수와 토큰 합계, agy의 원본 관측 수가 일치하는지 확인했다. Linux 컨테이너에서는 파서·집계 테스트를 실행했다. Windows에서의 실제 앱 실행은 검증 과제로 남아 있다.

## 2026-12-09 후속 설계와 macOS 메뉴 막대

- [여러 코딩 에이전트의 로컬 사용량 분석](docs/multi-agent-analytics.md)에 OpenCode, Codex, Claude Code, agy의 원본 선택, 중복 제거, 토큰 정규화와 인수 기준을 정리했다.
- macOS 빌드는 시작할 때 대시보드를 숨긴다. 로컬 릴리스 번들에서 macOS 활성화 정책 `accessory`, 메뉴 막대 항목 1개, 표시 중인 대시보드 0개를 확인했다. 잠긴 화면에서 아이콘 클릭 후 창을 열고 닫는 시나리오는 검증하지 못했다.

## 원격 저장소 정보

- **GitHub 저장소**: `https://github.com/jerry-leem/tokentray` (Public)
- **Git 원격**: `origin` → `https://github.com/jerry-leem/tokentray.git` (`main` 브랜치 추적 설정 완료)
- **운영 규칙**: 이후 모든 작업은 검사 통과 후 `main` 브랜치에 커밋하고 `origin`으로 푸시합니다. 토큰은 원격 URL이나 설정 파일에 저장하지 않고 푸시 시점에만 `~/.gemini/.env`의 자격 증명을 사용합니다.

## 전체 진행 현황

| Phase | 내용 | 상태 | 비고 |
| --- | --- | --- | --- |
| Phase 1 | Scaffold, Icons & Tray | 완료 | Tauri v2, React/TS/Tailwind v4, Material Symbols, 트레이 및 닫기 시 숨기기 |
| Phase 2 | Local Data Parser | 완료 | 읽기 전용 SQLite(v2 `session_message` + v1 `message`)·레거시 JSON·TPS/TTFT 파싱 및 57개 단위 테스트 |
| Phase 3 | Analytics UI & Charts | 완료 | Tauri IPC·로컬 설정 영속화, Recharts 대시보드·차트(토큰·캐시·TPS/TTFT·모델), 64개 테스트 |
| Phase 4 | i18n | 완료 | `react-i18next` 5개 언어(`ko`/`en`/`ja`/`zh-CN`/`vi`) + Rust 시스템 트레이 양방향 언어 동기화, 76개 테스트 |
| Phase 5 | Updater & Release Pipeline | 완료 | `tauri-plugin-updater`/`tauri-plugin-process`, 업데이트 배너·설정 UI, 5개 언어 번역(98키), GitHub Actions 릴리즈 파이프라인 |

---

## Phase 1: Scaffold, Icons & Tray (완료)

### 완료 내역
- **프론트엔드 스캐폴드**: React 18 + TypeScript + Vite 6 + Tailwind CSS v4 구성 (`package.json`, `vite.config.ts`, `tsconfig.json`, `index.html`, `src/main.tsx`, `src/index.css`).
- **오프라인 Material Symbols 번들**: `material-symbols` 패키지를 로컬 번들(`@import "material-symbols/rounded.css"`)하고 재사용 가능한 `<Icon />` 컴포넌트(`src/components/Icon.tsx`) 구현.
- **앱 및 트레이 아이콘 생성**: Google Material Symbols `token` 글리프 기반 `src-tauri/icons/token.svg`에서 `npx tauri icon`으로 전 OS 아이콘(`.ico`, `.icns`, `.png`)을 생성하고, macOS 메뉴 바 템플릿용 모노크롬 투명 PNG(`src-tauri/icons/tray-icon.png`) 추가.
- **Tauri v2 백엔드 및 시스템 트레이**:
  - `src-tauri/tauri.conf.json`: 앱 이름 `TokenTray`, 번들 ID `com.tokentray.app`, 메인 창 설정(`1080x720`, 최소 `800x600`).
  - `src-tauri/src/tray.rs`: 좌클릭 시 창 토글 및 `tray-refresh` 이벤트 발행, 우클릭 컨텍스트 메뉴(`Open TokenTray`, `Refresh Data`, `Language`, `Check for Updates`, `Quit`) 구현. macOS에서는 `tauri` 2.x의 `icon_templated` 메서드로 템플릿 아이콘을 적용(deprecated된 `icon_as_template` 대체).
  - `src-tauri/src/lib.rs`: 메인 창 닫기 요청(`WindowEvent::CloseRequested`)을 가로채 프로세스 종료 대신 트레이로 숨김 처리.
- **트레이 이벤트 연동 확인용 셸**: `src/App.tsx`에서 `tray-refresh` 이벤트를 수신해 횟수와 시각을 표시하는 기본 화면 구성.

### 검증 결과
- `./node_modules/.bin/tsc --noEmit`: 통과
- `./node_modules/.bin/vite build`: 통과 (`dist/` 및 `material-symbols-rounded` woff2 번들 생성 확인)
- `cargo fmt --manifest-path src-tauri/Cargo.toml -- --check`: 통과
- `cargo check --manifest-path src-tauri/Cargo.toml`: 통과
- `cargo test --manifest-path src-tauri/Cargo.toml`: 통과
- `cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings`: 경고 없이 통과
- 생성 아이콘 확인: `icon.ico`, `icon.icns`, `icon.png`, `tray-icon.png`, `token.svg` 모두 존재

---

## Phase 2: Local Data Parser (완료)

### 완료 내역
- **의존성 추가** (`src-tauri/Cargo.toml`): `rusqlite`(feature `bundled`), `chrono`(feature `serde`), 테스트용 `tempfile` 추가.
- **집계 모델 및 지표 계산** (`src-tauri/src/models.rs`):
  - 직렬화 구조체(`camelCase`): `DataSourceKind`, `DataSourceInfo`, `DailyStats`, `ModelStats`, `AnalyticsSummary`, `AnalyticsReport`, `AnalyticsFilter`.
  - KV Cache Hit Rate 계산(`calculate_cache_hit_rate`): 0으로 나누기 방지(`0.0`), `0.0..=100.0` 클램핑, provider별 `input`에 `cache.read`가 이미 포함되는 경우를 구분하는 `normalize_prompt_tokens` 적용.
  - 성능 지표 집계: `DailyStats`, `ModelStats`, `AnalyticsSummary`에 `avg_tps`, `avg_ttft_ms`, `tps_sample_count`, `ttft_sample_count` 추가(유효 샘플 산술평균, 샘플이 0건이면 `None`).
  - `aggregate_records`: 날짜 범위 및 모델 필터링, 날짜 오름차순 `daily`, 총 토큰 내림차순 `models`, 모델 필터 이전 전체 기준 `available_models` 생성.
- **데이터 경로 탐색 및 공통 메시지 파서** (`src-tauri/src/parser/mod.rs`):
  - 탐색 우선순위: 사용자 지정 경로 → `OPENCODE_DB` → `OPENCODE_DATA` → OS 기본 경로(Linux/macOS/Windows) → 레거시 JSON 폴백(`<data_dir>/storage/message/`).
  - OpenCode assistant JSON 페이로드 파싱: `providerID`/`provider_id`/`model.providerID`, `modelID`/`model_id`/`model.id`, `tokens.{input, output, reasoning, cache.{read, write}}`, `cost`, 초/밀리초 타임스탬프의 로컬 `YYYY-MM-DD` 변환, `time.{created, firstToken, streamed}` 기반 `ttft_ms`·`tps` 계산.
  - 통합 진입점 `load_analytics`: 로컬 데이터가 없을 때도 오류 대신 `DataSourceKind::None` 빈 리포트 반환.
- **읽기 전용 SQLite 파서** (`src-tauri/src/parser/sqlite.rs`):
  - `OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX`로 열어 실행 중인 OpenCode의 WAL DB를 잠그거나 수정하지 않음.
  - OpenCode v2 `session_message` 테이블을 우선 조회(`v2 ⊇ v1`)하고, 없으면 v1 `message` 테이블로 폴백.
  - `PRAGMA table_info(...)`로 컬럼(`data`, `type`, `time_created` 등)을 동적 확인해 스키마 변경에 대응. `session_message`의 `type = 'assistant'` 컬럼 힌트 지원.
- **레거시 JSON 폴백 파서** (`src-tauri/src/parser/legacy_json.rs`):
  - `<data_dir>/storage/message/` 하위 `.json` 파일을 재귀 탐색(단일 객체 및 배열 지원), 손상된 파일은 경고로 기록하고 전체 파싱을 중단하지 않음.
- **모듈 연결** (`src-tauri/src/lib.rs`): `pub mod models;` 및 `pub mod parser;` 등록(기존 트레이·창 숨김 동작 유지).

### TPS · TTFT · Prefill 추출 가능성 조사 결과 (OpenCode v2.4.4 실측)
로컬 OpenCode v2.4.4 데이터(`~/.local/share/opencode/opencode.db`, WAL 모드 읽기 전용) 및 로그(`~/.local/share/opencode/log/*.log`)를 조사한 결과입니다.

| 지표 | 추출 가능 여부 | 계산식 / 근거 | 비고 및 주의사항 |
| --- | --- | --- | --- |
| **TPS (출력 tokens/s)** | 가능 | `(tokens.output + tokens.reasoning) × 1000 / (time.streamed - time.firstToken)` | 도구 실행은 `streamed` ~ `completed` 구간에 발생해 순수 스트리밍 속도 측정 가능 |
| **TTFT (ms)** | 가능 | `time.firstToken - time.created` | v2.4.4(`2026-12-05`) 이후 메시지에만 기록. 이전 레거시 데이터는 `null` 처리 |
| **Prefill 시간** | 불가 | OpenCode DB·로그에 `prefill` / `prompt_eval_duration` 필드 없음 | TTFT가 유일한 상한 proxy(큐 대기 + prefill + 직렬화 포함). 정확한 prefill 값은 llama.cpp 서버 자체 로그에만 존재 |

- **추가 참고**: OpenCode v2.4.4에서는 `session_message` 테이블(`type = 'assistant'`, `data.model.{id, providerID}`, `data.time.{created, firstToken, streamed, completed}`)이 주 저장소이며 v1 `message` 행을 모두 포함합니다. Phase 2 파서에 즉시 반영했습니다.

### 검증 결과
- `cargo fmt --manifest-path src-tauri/Cargo.toml -- --check`: 통과 (exit 0)
- `cargo test --manifest-path src-tauri/Cargo.toml`: 57개 단위 테스트 전부 통과 (57 passed, 0 failed, exit 0)
- `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`: 경고 없이 통과 (exit 0)

---

## Phase 3: Analytics UI & Charts (완료)

### 완료 내역
- **로컬 설정 영속화 (`src-tauri/src/settings.rs`)**:
  - `AppSettings` 구조체(`customPath`, `language`, `camelCase` 직렬화)를 Tauri 앱 설정 디렉터리(`app_config_dir()/settings.json`)에 읽고 쓰는 `settings_file_path`, `load_settings_from_path`, `save_settings_to_path`, `load_settings`, `save_settings` 구현.
  - 공백 문자열을 `None`으로 정규화(`normalized()`)하고 상위 디렉터리를 자동 생성. `tempfile` 기반 단위 테스트 7건 추가.
- **Tauri IPC 커맨드 및 트레이 연동 (`src-tauri/src/lib.rs`, `src-tauri/src/tray.rs`)**:
  - `get_analytics(filter, custom_path)`, `get_settings()`, `save_settings(settings)` IPC 커맨드 등록 (`custom_path` 미지정 시 저장된 설정의 `customPath` 사용).
  - 트레이 메뉴에 `Settings` 항목을 추가해 창을 표시하고 `tray-open-settings` 이벤트 발행(`tray-refresh` 포함 기존 이벤트 정합성 유지).
- **프론트엔드 타입·포맷·차트 라이브러리**:
  - `recharts` 설치 (`package.json`, `package-lock.json`).
  - `src/types/analytics.ts`: Rust `models.rs` 및 `settings.rs`의 `camelCase` 직렬화 구조체와 1:1 일치하는 TypeScript 타입 정의 (`avgTps`, `avgTtftMs`, `tpsSampleCount`, `ttftSampleCount` 포함).
  - `src/utils/format.ts`: 숫자 축약/정밀 포맷, 퍼센트, TPS, TTFT, 로컬 `YYYY-MM-DD` 날짜 범위 계산 유틸리티 구현.
- **대시보드 UI 및 차트 컴포넌트** (외부 아이콘 라이브러리 없이 로컬 번들 Google Material Symbols `<Icon />`만 사용):
  - `src/components/KpiCards.tsx`: Total Tokens(`token`), KV Cache Hit Rate(`bolt`), Cached Tokens Saved(`database`), Top Used Model(`memory`), Avg TPS(`speed`), Avg TTFT(`timer`) 6종 요약 카드(유효 샘플 수 및 데이터 없음 `—` 표시).
  - `src/components/TokenUsageChart.tsx`: 일별 토큰 사용량 스택 바 차트(Uncached Input, Cache Read, Cache Write, Output, Reasoning).
  - `src/components/CacheHitRateChart.tsx`: 일별 KV Cache Hit Rate 영역 차트(0%–100%, 툴팁에 `cacheRead / totalPromptTokens` 표시).
  - `src/components/PerformanceChart.tsx`: 일별 TPS & TTFT 이중 Y축 추이 라인 차트(`connectNulls={false}`로 누락 날짜 빈 구간 처리, OpenCode 미기록 Prefill 시간에 대한 TTFT 상한 참고 안내 포함).
  - `src/components/ModelBreakdown.tsx`: 모델별 토큰 점유율 가로 막대 차트 + 상세 테이블(점유율, 총 토큰, 요청 수, 평균 KV Cache Hit Rate, 평균 TPS, 평균 TTFT).
  - `src/components/SettingsModal.tsx`: 현재 감지된 데이터 소스 정보 표시, 사용자 지정 OpenCode DB/데이터 경로 저장 및 기본값 초기화.
  - `src/App.tsx`: 헤더 컨트롤(데이터 소스 상태 배지, `7d`/`30d`/`90d`/`all`/`custom` 날짜 범위 필터, 모델 필터, 언어 선택기 셸, 수동 새로고침, 설정 버튼), `tray-refresh`·`tray-open-settings` 이벤트 리스너, 로딩·오류·데이터 없음·경고 배너 상태 처리.

### 검증 결과
- `./node_modules/.bin/tsc --noEmit`: 통과 (exit 0)
- `./node_modules/.bin/vite build`: 통과 (exit 0, `material-symbols-rounded` woff2 로컬 번들 확인)
- `cargo fmt --manifest-path src-tauri/Cargo.toml -- --check`: 통과 (exit 0)
- `cargo test --manifest-path src-tauri/Cargo.toml`: 64개 단위 테스트 전부 통과 (64 passed, 0 failed, exit 0)
- `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`: 경고 없이 통과 (exit 0)

---

## Phase 4: i18n (완료)

### 완료 내역
- **프론트엔드 i18n 설정 (`src/i18n/`, `src/main.tsx`, `package.json`)**:
  - `i18next`, `react-i18next`, `i18next-browser-languagedetector` 패키지 설치.
  - `src/i18n/index.ts`: 5개 지원 언어(`ko`, `en`, `ja`, `zh-CN`, `vi`) 및 고유 표시명(`LANGUAGE_LABELS`), 지역/변형 로케일 정규화 헬퍼(`normalizeLanguage`, 예: `ko-KR` → `ko`, `zh`/`zh-Hans`/`zh-CN` → `zh-CN`, 미지원 언어 → `en`), OS/브라우저 로케일 자동 감지(`order: ["navigator"]`, `caches: []`) 및 `en` 폴백 구성.
  - 5개 로케일 번역 JSON 작성 (`src/i18n/locales/ko.json`, `en.json`, `ja.json`, `zh-CN.json`, `vi.json`, 각 85개 키 완전 일치).
  - `src/main.tsx`에서 `import "./i18n"`으로 앱 시작 시 초기화.
- **전체 React UI 번역 적용 및 언어 동기화 (`src/App.tsx`, `src/components/*.tsx`)**:
  - `App.tsx`, `KpiCards.tsx`, `TokenUsageChart.tsx`, `CacheHitRateChart.tsx`, `PerformanceChart.tsx`, `ModelBreakdown.tsx`, `SettingsModal.tsx`의 모든 사용자 노출 문자열(헤더, 필터, KPI, 차트 제목·범례·툴팁·안내문, 테이블 헤더, 설정 모달, 로딩·오류·빈 상태·경고 메시지)을 `useTranslation()` / `<Trans />`로 교체(아이콘은 기존 로컬 번들 Google Material Symbols `<Icon />` 유지).
  - 앱 시작 시 `get_settings()`의 저장된 `language`를 우선 적용하고, 없으면 감지된 언어로 `set_tray_language`를 호출해 트레이와 UI 언어를 일치시킴. `<html lang>` 속성도 활성 언어에 맞춰 동기화.
  - 헤더 언어 선택기 변경 시 `i18n.changeLanguage` → `save_settings` 영속화 → `set_tray_language` IPC 호출로 Rust 트레이 메뉴 즉시 갱신.
  - Rust에서 발행하는 `tray-language-changed` 이벤트를 수신해 트레이 메뉴에서 선택한 언어를 React UI에 즉시 반영.
- **Rust 시스템 트레이 메뉴 다국어화 및 양방향 동기화 (`src-tauri/src/tray.rs`, `src-tauri/src/lib.rs`)**:
  - `normalize_language`, `TrayLabels`, `tray_labels`로 5개 언어별 트레이 메뉴 라벨(`Open TokenTray`, `Refresh Data`, `Settings`, `Language`, `Check for Updates`, `Quit`) 매핑 구현.
  - `Language` 항목을 `CheckMenuItem` 기반 서브메뉴(`한국어`, `English`, `日本語`, `简体中文`, `Tiếng Việt`)로 구성해 현재 선택된 언어에 체크 표시.
  - `set_tray_language(app, language)` Tauri IPC 커맨드 추가 및 `setup` 시 저장된 `AppSettings.language`로 초기 트레이 메뉴 구성(없으면 `en`).
  - 트레이의 Language 서브메뉴 항목 클릭 시 `AppSettings.language` 저장(`custom_path` 보존) → 트레이 메뉴 즉시 재구성 → 메인 창에 `tray-language-changed` 이벤트 발행.
  - Rust 단위 테스트 12건 추가(언어 정규화 변형/폴백, 5개 언어 라벨 매핑, 메뉴 ID 매핑 등).

### 검증 결과
- `./node_modules/.bin/tsc --noEmit`: 통과 (exit 0)
- `./node_modules/.bin/vite build`: 통과 (exit 0, `material-symbols-rounded` woff2 로컬 번들 유지 확인)
- 5개 로케일 JSON 키 정합성 검증: 85개 키 전부 일치 (누락 0, 여분 0, exit 0)
- `cargo fmt --manifest-path src-tauri/Cargo.toml -- --check`: 통과 (exit 0)
- `cargo test --manifest-path src-tauri/Cargo.toml`: 76개 단위 테스트 전부 통과 (기존 64개 + 신규 12개, 76 passed, 0 failed, exit 0)
- `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`: 경고 없이 통과 (exit 0)

---

## Phase 5: Updater & Release Pipeline (완료)

### 완료 내역
- **Tauri v2 Updater & Process 플러그인 설정 (`src-tauri/Cargo.toml`, `src-tauri/src/lib.rs`, `src-tauri/capabilities/default.json`, `src-tauri/tauri.conf.json`, `src-tauri/src/tray.rs`)**:
  - `tauri-plugin-updater = "2"`, `tauri-plugin-process = "2"` 의존성 추가 및 `run()`에 두 플러그인 등록.
  - `src-tauri/capabilities/default.json`에 `"updater:default"`, `"process:default"` 권한 추가.
  - `src-tauri/tauri.conf.json`에 `bundle.createUpdaterArtifacts: true` 및 `plugins.updater` (`endpoints`: `https://github.com/jerry-leem/tokentray/releases/latest/download/latest.json`, `pubkey`) 구성.
  - `src-tauri/src/tray.rs`의 `check_updates` 메뉴 클릭 시 메인 창을 표시·포커스(`show_main_window`)한 뒤 `tray-check-updates` 이벤트를 발행하도록 연결.
  - `package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json` 버전 모두 `0.1.0` 일치 확인.
- **프론트엔드 업데이터 UI 및 플로우 (`src/components/UpdateBanner.tsx`, `src/App.tsx`, `src/components/SettingsModal.tsx`, `src/i18n/locales/*.json`)**:
  - `@tauri-apps/plugin-updater`, `@tauri-apps/plugin-process` 설치 (`package.json`, `package-lock.json`).
  - `src/components/UpdateBanner.tsx` 신규 구현: 로컬 번들 Google Material Symbols(`<Icon />`)만 사용하며 새 버전 알림(`upgrade`), 릴리즈 노트, 다운로드 진행률 바(`Started`/`Progress`/`Finished`), "업데이트 후 다시 시작" 버튼(`downloadAndInstall` + `relaunch`), 최신 버전/오류/닫기 상태 지원.
  - `src/App.tsx`: 앱 시작 시 조용한 자동 업데이트 확인(네트워크 오류·개발 모드 실패 시 무시), 트레이 `tray-check-updates` 이벤트 및 설정에서의 수동 확인 연동.
  - `src/components/SettingsModal.tsx`: `@tauri-apps/api/app`의 `getVersion()` 기반 현재 버전 표시(폴백 `0.1.0`), `upgrade` 아이콘이 있는 "업데이트 확인" 버튼 및 상태 피드백 추가.
  - 5개 로케일 JSON(`en.json`, `ko.json`, `ja.json`, `zh-CN.json`, `vi.json`)에 `updater` 섹션 10개 키와 `settings` 3개 키 추가(파일당 98개 키 100% 일치).
- **GitHub Actions 릴리즈 파이프라인 (`.github/workflows/release.yml`)**:
  - `v*.*.*` 태그 푸시 및 `workflow_dispatch` 트리거, `permissions: contents: write`.
  - 4개 매트릭스 빌드 타깃(`macos-latest` arm64/x86_64, `ubuntu-22.04`, `windows-latest`) 및 `tauri-apps/tauri-action@v0` (`includeUpdaterJson: true`, `tagName: 'v__VERSION__'`, `releaseDraft: false`) 구성.

### 검증 결과
- `./node_modules/.bin/tsc --noEmit`: 통과 (exit 0)
- `./node_modules/.bin/vite build`: 통과 (exit 0, `material-symbols-rounded` woff2 로컬 번들 유지 확인)
- 5개 로케일 JSON 키 정합성 검증: 98개 키 전부 일치 (누락 0, 여분 0, exit 0)
- `cargo fmt --manifest-path src-tauri/Cargo.toml -- --check`: 통과 (exit 0)
- `cargo test --manifest-path src-tauri/Cargo.toml`: 76개 단위 테스트 전부 통과 (76 passed, 0 failed, exit 0)
- `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`: 경고 없이 통과 (exit 0)
- `.github/workflows/release.yml` YAML 문법 검증: 통과 (4개 매트릭스 항목 확인, exit 0)
