#!/usr/bin/env bash
# TokenTray macOS 자동 설치 스크립트
# 최신 GitHub Release .dmg를 내려받아 /Applications에 설치하고
# Gatekeeper 격리 속성(com.apple.quarantine)을 제거한다.
#
# 사용법:
#   curl -fsSL https://raw.githubusercontent.com/jerry-leem/tokentray/main/scripts/install-macos.sh | bash
#   bash -s -- 0.1.2   # 특정 버전 지정
set -euo pipefail

REPO="jerry-leem/tokentray"
INSTALL_DIR="${INSTALL_DIR:-/Applications}"

if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "오류: 이 스크립트는 macOS에서만 실행할 수 있습니다." >&2
  exit 1
fi

case "$(uname -m)" in
  arm64) ARCH="aarch64" ;;
  x86_64) ARCH="x64" ;;
  *)
    echo "오류: 지원하지 않는 아키텍처입니다: $(uname -m) (arm64/x86_64만 지원)" >&2
    exit 1
    ;;
esac

if [[ -n "${1:-}" ]]; then
  VERSION="${1#v}"
else
  echo "최신 버전을 조회 중..."
  VERSION="$(curl -fsSL "https://api.github.com/repos/${REPO}/releases/latest" \
    | sed -n 's/.*"tag_name": *"\([^"]*\)".*/\1/p' | head -n 1)"
  VERSION="${VERSION#v}"
  if [[ -z "$VERSION" ]]; then
    echo "오류: 최신 릴리즈 버전을 조회할 수 없습니다." >&2
    exit 1
  fi
fi

DMG_URL="https://github.com/${REPO}/releases/download/v${VERSION}/TokenTray_${VERSION}_${ARCH}.dmg"
echo "TokenTray v${VERSION} (${ARCH}) 설치 중..."

WORK_DIR="$(mktemp -d)"
MOUNT_DIR="${WORK_DIR}/mnt"
TMP_DMG="${WORK_DIR}/TokenTray.dmg"

cleanup() {
  hdiutil detach "$MOUNT_DIR" -quiet >/dev/null 2>&1 || true
  rm -rf "$WORK_DIR"
}
trap cleanup EXIT

mkdir -p "$MOUNT_DIR"

echo ".dmg 다운로드 중: $DMG_URL"
curl -fSL -o "$TMP_DMG" "$DMG_URL"

echo ".dmg 마운트 중..."
hdiutil attach "$TMP_DMG" -nobrowse -quiet -mountpoint "$MOUNT_DIR"

if [[ ! -d "$MOUNT_DIR/TokenTray.app" ]]; then
  echo "오류: 마운트된 볼륨에서 TokenTray.app을 찾을 수 없습니다." >&2
  exit 1
fi

if pgrep -x "TokenTray" >/dev/null 2>&1; then
  echo "실행 중인 TokenTray를 종료합니다..."
  osascript -e 'quit app "TokenTray"' >/dev/null 2>&1 || true
  sleep 1
fi

if [[ -d "$INSTALL_DIR/TokenTray.app" ]]; then
  echo "기존 설치를 제거합니다: $INSTALL_DIR/TokenTray.app"
  rm -rf "$INSTALL_DIR/TokenTray.app"
fi

echo "설치 중: $INSTALL_DIR/TokenTray.app"
ditto "$MOUNT_DIR/TokenTray.app" "$INSTALL_DIR/TokenTray.app"

echo "Gatekeeper 격리 속성을 제거합니다 (xattr -cr)..."
xattr -cr "$INSTALL_DIR/TokenTray.app"

hdiutil detach "$MOUNT_DIR" -quiet

echo ""
echo "설치 완료: $INSTALL_DIR/TokenTray.app"
echo "다음 명령으로 실행할 수 있습니다: open $INSTALL_DIR/TokenTray.app"
