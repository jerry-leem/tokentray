# TokenTray

**TokenTray**는 OpenCode, Codex, Claude Code, Antigravity의 로컬 기록을 읽기 전용으로 분석해 **모델별 사용량**, **일별 토큰 사용량**, **KV Cache Hit Rate**, **TPS·TTFT 성능 지표**를 시각화하는 경량 크로스플랫폼 시스템 트레이 데스크톱 앱입니다.

> **안내:** TokenTray는 비공식 커뮤니티 분석 도구입니다. 모든 분석은 사용자의 로컬 환경에서만 수행되며 외부 서버로 데이터를 전송하지 않습니다.

---

## 주요 기능

- **안전한 로컬 데이터 파싱**: 실행 중인 OpenCode의 WAL 모드 SQLite DB(`opencode.db`)를 읽기 전용(`SQLITE_OPEN_READ_ONLY`)으로만 열어 잠금이나 변조 없이 읽습니다. OpenCode v2 `session_message` 및 v1 `message` 테이블과 레거시 JSON 저장소를 모두 지원합니다.
- **KPI 요약 카드**: 총 토큰(Input / Output / Reasoning), 전체 KV Cache Hit Rate, 캐시로 절약한 토큰(`cache.read`), 최다 사용 모델, 평균 TPS 및 평균 TTFT를 한눈에 확인합니다.
- **4종 인터랙티브 차트**:
  1. **일별 토큰 사용량**: Uncached Input, Cache Read, Cache Write, Output, Reasoning 스택 바 차트
  2. **일별 KV Cache Hit Rate**: 0%–100% 추이 영역 차트 (`cache.read / total_prompt_tokens` 툴팁 표시)
  3. **일별 TPS & TTFT 추이**: 스트리밍 출력 속도(tokens/s)와 첫 토큰 응답 시간(ms) 이중 축 라인 차트
  4. **모델별 사용량 분석**: 모델별 토큰 점유율 가로 막대 차트 및 상세 테이블(요청 수, 캐시 적중률, 평균 TPS·TTFT)
- **시스템 트레이 상주**: 창을 닫아도 종료되지 않고 트레이로 숨겨지며, 트레이 아이콘 좌클릭 한 번으로 대시보드를 열고 최신 데이터를 즉시 새로고침합니다.
- **5개 언어 지원**: 한국어(`ko`), English(`en`), 日本語(`ja`), 简体中文(`zh-CN`), Tiếng Việt(`vi`)를 지원하며 UI와 OS 시스템 트레이 메뉴 언어가 양방향으로 동기화됩니다.
- **자동 업데이트**: GitHub Releases 기반 서명 검증 업데이터(`tauri-plugin-updater`)로 새 버전 확인·다운로드·재시작을 앱 내에서 처리합니다.

---

## 설치 방법

[GitHub Releases 최신 페이지](https://github.com/jerry-leem/tokentray/releases/latest)에서 운영체제에 맞는 설치 파일을 내려받으세요.

### macOS (Apple Silicon / Intel)

#### 자동 설치 (권장)

아래 명령 한 번으로 Apple Silicon / Intel 자동 감지, 최신 `.dmg` 다운로드, `/Applications` 복사 및 Gatekeeper 격리 속성 제거(`xattr -cr`)까지 한 번에 처리됩니다.

```bash
curl -fsSL https://raw.githubusercontent.com/jerry-leem/tokentray/main/scripts/install-macos.sh | bash
```

특정 버전을 설치하려면 버전을 인자로 전달합니다: `bash -s -- 0.1.2`

#### 수동 설치

1. 사용 중인 Mac에 맞는 `.dmg` 파일을 내려받습니다.
   - Apple Silicon (M1/M2/M3/M4): `TokenTray_<버전>_aarch64.dmg`
   - Intel Mac: `TokenTray_<버전>_x64.dmg`
2. `.dmg` 파일을 열고 **TokenTray**를 **Applications** 폴더로 드래그합니다.
3. 별도 Apple 개발자 공증이 포함되지 않은 릴리즈이므로, 처음 실행 시 Gatekeeper 경고가 나타나면 터미널에서 아래 명령을 한 번 실행한 뒤 다시 엽니다.

```bash
xattr -cr /Applications/TokenTray.app
```

### Windows 11 (x64)

1. 아래 설치 파일 중 하나를 내려받아 실행합니다.
   - NSIS 설치 파일: `TokenTray_<버전>_x64-setup.exe`
   - MSI 설치 파일: `TokenTray_<버전>_x64_en-US.msi`
2. 설치 마법사를 완료한 뒤 시작 메뉴에서 **TokenTray**를 실행합니다.

### Linux (x64)

- **AppImage**:
  ```bash
  chmod +x TokenTray_<버전>_amd64.AppImage
  ./TokenTray_<버전>_amd64.AppImage
  ```
- **Debian / Ubuntu (`.deb`)**:
  ```bash
  sudo apt install ./TokenTray_<버전>_amd64.deb
  tokentray
  ```

---

## 사용 방법

### 1. 시스템 트레이 조작

- **좌클릭**: TokenTray 대시보드 창을 열거나 숨깁니다. 창이 열릴 때 로컬 에이전트 기록을 자동으로 새로고침합니다.
- **우클릭 (컨텍스트 메뉴)**:
  - **TokenTray 열기**: 대시보드 창을 앞으로 표시합니다.
  - **데이터 새로고침**: 로컬 에이전트 기록을 다시 읽어 차트를 갱신합니다.
  - **설정** 메뉴에서 데이터 경로와 업데이트 설정을 변경할 수 있습니다.
  - **언어**: 5개 언어 중 하나를 선택해 앱과 트레이 메뉴 언어를 즉시 변경합니다.
  - **업데이트 확인**: GitHub Releases에서 새 버전을 확인합니다.
  - **종료**: 트레이 상주 프로세스를 완전히 종료합니다.
- **창 닫기 버튼**: 대시보드 창의 닫기(`X`) 버튼을 누르면 앱이 종료되지 않고 시스템 트레이로 숨겨집니다.

### 2. 에이전트 비교와 데이터 경로

대시보드 상단의 해·달 버튼으로 라이트 모드와 다크 모드를 전환합니다. 선택한 모드는 다음 실행에도 적용됩니다.

대시보드에서 기간과 에이전트를 선택하면 해당 범위의 모델을 고를 수 있습니다. 에이전트별 표에는 토큰 합계와 비용·캐시·성능 지표에 사용한 표본 수가 표시됩니다. Excel에도 선택한 필터와 같은 소계가 들어갑니다. Antigravity의 캐시 포함 방식이 확인되지 않은 원본 카운터는 별도로 표시합니다.

설정에서 Codex 홈(기본 `~/.codex`), Claude Code 설정 디렉터리(기본 `~/.claude`), Antigravity의 `brain` 디렉터리를 지정할 수 있습니다. 기본 경로 탐색과 계산식은 [에이전트별 분석 기준](docs/multi-agent-analytics.md)에 정리했습니다.

#### OpenCode 경로 우선순위

TokenTray는 다음 우선순위로 로컬 OpenCode 데이터를 자동 탐색합니다.

1. **설정 모달에서 지정한 사용자 경로** (앱 설정 파일에 영구 저장)
2. **환경 변수**: `OPENCODE_DB` (SQLite 파일 직접 지정) 또는 `OPENCODE_DATA` (데이터 디렉터리 지정)
3. **OS 기본 경로**:
   - **macOS**: `~/.local/share/opencode/opencode.db` (폴백: `~/Library/Application Support/opencode/opencode.db`)
   - **Linux**: `${XDG_DATA_HOME:-$HOME/.local/share}/opencode/opencode.db`
   - **Windows 11**: `%APPDATA%\opencode\opencode.db` (폴백: `%LOCALAPPDATA%\opencode\opencode.db`, `%USERPROFILE%\.local\share\opencode\opencode.db`)
4. **레거시 JSON 폴백**: `opencode.db`가 없으면 `<data_dir>/storage/message/` 하위 JSON 파일을 스캔합니다.

다른 위치에 있는 DB나 폴더를 분석하려면 상단 **설정** 아이콘 또는 트레이 메뉴의 **설정**을 열어 경로를 입력하고 저장하세요. **기본값으로 초기화**를 누르면 자동 감지로 돌아갑니다.

### 3. 필터 및 지표 해석

- **기간 필터**: `7일`, `30일`, `90일`, `전체`, `직접 지정` 중 선택할 수 있습니다.
- **모델 필터**: 전체 모델 또는 특정 `provider/model` 단위로 추이를 필터링합니다.
- **TPS & TTFT 지표**:
  - **TPS**: `(output + reasoning) / (streamed - firstToken)` 기준 순수 스트리밍 출력 속도입니다.
  - **TTFT**: `firstToken - created` 기준 첫 토큰 응답 시간입니다. OpenCode는 별도의 Prefill 시간을 기록하지 않으므로 TTFT는 큐 대기·Prefill·직렬화가 포함된 상한 참고치로 표시됩니다.
  - 타임스탬프 필드가 없는 이전 버전 메시지는 평균 계산에서 제외되며, 유효 샘플이 없는 구간은 `—`로 표시됩니다.

상단의 **Excel** 버튼을 누르고 저장 위치를 선택하면 현재 기간과 모델 필터가 적용된 차트와 표를 `.xlsx` 파일로 저장합니다. 차트 시트에서 각 차트를 편집할 수 있습니다. 일별 데이터 시트에는 차트의 원본 값이, 모델 시트에는 상위 8개 점유율 차트에 포함되지 않은 모델까지 모두 담깁니다.

### 4. 자동 업데이트

- 앱 실행 시 백그라운드에서 최신 릴리즈를 조용히 확인하며, 새 버전이 있으면 상단에 업데이트 배너가 표시됩니다.
- 트레이 메뉴의 **업데이트 확인** 또는 **설정** 모달의 업데이트 확인 버튼으로 언제든 수동 확인할 수 있습니다.
- **업데이트 및 재시작**을 클릭하면 서명 검증 후 자동으로 설치하고 앱을 다시 시작합니다.

---

## 소스에서 빌드하기

### 사전 요구 사항

- Node.js 22+
- Rust 안정 버전 (`rustup`)
- Tauri v2 플랫폼별 빌드 도구 ([Tauri 공식 가이드](https://v2.tauri.app/start/prerequisites/))

### 개발 실행 및 빌드

```bash
# 의존성 설치
npm install

# 개발 모드로 실행
npm run tauri dev

# 프로덕션 번들 빌드
npm run tauri build
```

### 테스트 및 정적 검사

```bash
# 프론트엔드 타입 검사 및 빌드
npx tsc --noEmit
npm run build

# Rust 포맷, 단위 테스트, 클리피 검사
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
```
