# TokenTray 구현 경과

`SPEC.md`의 5단계 마일스톤을 순서대로 진행하며, Phase가 끝날 때마다 완료 내역과 다음 세션 인계 사항을 이 파일에 기록합니다.

## 전체 진행 현황

| Phase | 내용 | 상태 | 비고 |
| --- | --- | --- | --- |
| Phase 1 | Scaffold, Icons & Tray | 완료 | Tauri v2, React/TS/Tailwind v4, Material Symbols, 트레이 및 닫기 시 숨기기 |
| Phase 2 | Local Data Parser | 대기 | 다음 세션 시작 지점 |
| Phase 3 | Analytics UI & Charts | 대기 | - |
| Phase 4 | i18n | 대기 | 5개 언어 + Rust 트레이 메뉴 동기화 |
| Phase 5 | Updater & Release Pipeline | 대기 | `tauri-plugin-updater` + GitHub Actions |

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

## 다음 세션 인계 사항 (Phase 2: Local Data Parser)

다음 세션에서는 **Phase 2 - Local Data Parser**부터 시작하면 됩니다.

- `src-tauri/Cargo.toml`에 `rusqlite`(feature `bundled`), `chrono` 의존성 추가.
- `src-tauri/src/models.rs`: 일별/모델별 집계 구조체(`DailyStats`, `ModelStats`, 전체 요약 등) 정의.
- `src-tauri/src/parser/mod.rs`: OpenCode 데이터 경로 탐색 우선순위 구현(사용자 지정 경로 -> `OPENCODE_DB`/`OPENCODE_DATA` 환경 변수 -> OS 기본 경로 -> 레거시 JSON 폴백).
- `src-tauri/src/parser/sqlite.rs`: `SQLITE_OPEN_READ_ONLY | SQLITE_OPEN_NO_MUTEX` 읽기 전용 모드로 `opencode.db` 파싱, `PRAGMA table_info(...)` 기반 스키마 유연성 확보.
- `src-tauri/src/parser/legacy_json.rs`: `<data_dir>/storage/message/` JSON 파일 폴백 파서 구현.
- KV Cache Hit Rate 계산(0으로 나누기 방지, 0%–100% 클램핑, provider별 중복 집계 방지) 및 목 픽스처 기반 Rust 단위 테스트 작성·검증.
