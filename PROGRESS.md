# TokenTray 구현 경과

`SPEC.md`의 5단계 마일스톤을 순서대로 진행하며, Phase가 끝날 때마다 완료 내역과 다음 세션 인계 사항을 이 파일에 기록합니다.

## 원격 저장소 정보

- **GitHub 저장소**: `https://github.com/jerry-leem/tokentray` (Public)
- **Git 원격**: `origin` → `https://github.com/jerry-leem/tokentray.git` (`main` 브랜치 추적 설정 완료)
- **운영 규칙**: 이후 모든 작업은 검사 통과 후 `main` 브랜치에 커밋하고 `origin`으로 푸시합니다. 토큰은 원격 URL이나 설정 파일에 저장하지 않고 푸시 시점에만 `~/.gemini/.env`의 자격 증명을 사용합니다.

## 전체 진행 현황

| Phase | 내용 | 상태 | 비고 |
| --- | --- | --- | --- |
| Phase 1 | Scaffold, Icons & Tray | 완료 | Tauri v2, React/TS/Tailwind v4, Material Symbols, 트레이 및 닫기 시 숨기기 |
| Phase 2 | Local Data Parser | 완료 | 읽기 전용 SQLite(v2 `session_message` + v1 `message`)·레거시 JSON·TPS/TTFT 파싱 및 57개 단위 테스트 |
| Phase 3 | Analytics UI & Charts | 대기 | 다음 세션 시작 지점 (토큰·캐시 + TPS·TTFT 시각화 포함) |
| Phase 4 | i18n | 대기 | 5개 언어 + Rust 트레이 메뉴 동기화 |
| Phase 5 | Updater & Release Pipeline | 대기 | `tauri-plugin-updater` + GitHub Actions (`jerry-leem/tokentray`) |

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

## 다음 세션 인계 사항 (Phase 3: Analytics UI & Charts)

다음 세션에서는 **Phase 3 - Analytics UI & Charts**부터 시작합니다.

- **Tauri IPC 커맨드 연결** (`src-tauri/src/lib.rs` 등):
  - `get_analytics(filter: AnalyticsFilter, custom_path: Option<String>) -> Result<AnalyticsReport, String>`
  - 설정 저장/조회 커맨드(사용자 지정 데이터 경로 `custom_path`, 선택 언어 등 로컬 앱 설정 영속화)
- **프론트엔드 타입 및 차트 라이브러리**:
  - `src/types/analytics.ts`: `AnalyticsReport`, `DailyStats`, `ModelStats`, `AnalyticsSummary`, `AnalyticsFilter`, `DataSourceInfo` (`avgTps`, `avgTtftMs`, `tpsSampleCount`, `ttftSampleCount` 포함)
  - `recharts` 또는 `echarts` 설치
- **대시보드 UI 구성** (모든 아이콘은 `<Icon />` Google Material Symbols만 사용):
  - 헤더 컨트롤: 날짜 범위 필터(`7d`, `30d`, `90d`, `all`, `custom`), 모델 필터(`All Models` / `provider/model`), 수동 새로고침, 언어 전환, 설정 모달
  - KPI 요약 카드: Total Tokens, Overall KV Cache Hit Rate, Cached Tokens Saved, Top Used Model, 그리고 **Avg TPS** (`speed`) · **Avg TTFT** (`timer`) 표시 (샘플이 없는 구간은 데이터 없음 표시)
  - 시각화 차트:
    1. **Daily Token Usage** (스택 바 차트: Uncached Input, Cache Read, Cache Write, Output, Reasoning)
    2. **Daily KV Cache Hit Rate** (라인/영역 차트, 0%–100%, 툴팁에 `cache.read / total_prompt_tokens`)
    3. **Daily TPS & TTFT 추이 차트** (샘플이 존재하는 날짜 기준 라인 차트, `null` 날짜는 빈 구간/데이터 없음 처리, Prefill 시간은 OpenCode 미기록으로 TTFT를 상한 참고치로 안내)
    4. **Model Usage Breakdown** (도넛/가로 막대 차트 + 테이블: 토큰 점유율, 요청 수, 평균 KV Cache Hit Rate, 평균 TPS, 평균 TTFT)
  - `SettingsModal.tsx`: 사용자 지정 OpenCode DB/데이터 경로 설정 및 초기화
- **트레이 연동**: `tray-refresh` 수신 시 `get_analytics` 재호출, `tray-open-settings` 수신 시 설정 모달 열기.
- **Phase 5 참고**: GitHub 원격이 `https://github.com/jerry-leem/tokentray`로 생성되었으므로 추후 `tauri.conf.json` 업데이터 엔드포인트의 `<OWNER>`에는 `jerry-leem`을 사용합니다.
