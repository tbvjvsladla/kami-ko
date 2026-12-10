# 설치와 에이전트 연결

기준 대상은 x86_64 Windows 10/11, Ubuntu 22.04/24.04+ 및 Debian 계열 Linux, Ubuntu WSL2다. ARM64·macOS용 설치기는 제공하지 않는다. 지원 대상과 실제 검증 상태는 [README](../README.md)에서 구분한다.

## 먼저 전체 폴더를 배치한다

`SKILL.md`만 복사하면 실행기·라이브러리 계약·폰트가 빠진다. 받은 **전체 폴더를 최종 위치에 먼저 복사**한 뒤 그곳에서 설치한다. 같은 이름의 기존 폴더가 있으면 덮어쓰지 말고 중단한다. 설치 후 이동하면 Python 가상환경과 빌드 결과는 재생성이 필요할 수 있다.

| 에이전트 | 개인 설치 위치 | 확인·호출 |
|---|---|---|
| Codex | 사용자 홈의 `.agents/skills/kami-ko` | 새 세션에서 스킬 목록 확인, `$kami-ko`로 요청 |
| Claude Code | 사용자 홈의 `.claude/skills/kami-ko` | 새 세션에서 `/kami-ko` 또는 자연어 요청 |
| Hermes | 사용할 실제 프로필 홈의 `skills/kami-ko` | 같은 프로필의 `hermes skills list`, 세션에서 `/kami-ko` 또는 자연어 요청 |

Codex는 프로젝트 `.agents/skills`, Claude Code는 프로젝트 `.claude/skills`에도 둘 수 있다. 두 위치에 같은 이름을 중복 배치하지 않는다. Hermes 기본 홈은 `~/.hermes`이지만 named profile·`HERMES_HOME` 설정을 쓰면 실제 홈을 확인한다. Windows 네이티브와 WSL은 별도 설치 환경이다. Windows의 venv·Node를 WSL에서 재사용하지 않는다.

Windows 현지 회신에서는 작업 프로젝트의 `.hermes/skills/kami-ko`가 실제 `skill_view`로 읽혔다. 프로젝트 범위 설치는 같은 작업 디렉터리에서 목록·실제 스킬 경로·실행기 root를 함께 확인한다. 프로젝트 밖에서 검색되지 않는 결과를 개인 프로필 설치 실패로 해석하지 않는다. Hermes slash 호출 형식은 [공식 스킬 안내](https://hermes-agent.nousresearch.com/docs/user-guide/features/skills#using-skills)(2026-10-01 재확인)에 따른다. 현지 증거의 호출은 slash 입력이 아닌 실제 `skill_view` 도구 호출이었다.

근거(2026-09-10 확인): [OpenAI 로컬 스킬](https://learn.chatgpt.com/docs/build-skills#where-codex-loads-local-skills), [Claude Code 스킬](https://code.claude.com/docs/en/skills), [Hermes 스킬](https://hermes-agent.nousresearch.com/docs/user-guide/features/skills). 명령 목록 노출은 문서 렌더 성공이나 호스트의 OS 지원 인증이 아니다.

### Linux / WSL의 복사 예

다음은 사용자가 선택한 개인 위치로 복사하는 예다. 이미 설치된 프로필이나 스킬은 바꾸지 않는다.

```bash
(
  set -euo pipefail
  KAMI_SOURCE="/받은/패키지/kami-ko"
  KAMI_DEST="$HOME/.agents/skills/kami-ko" # Claude: .claude/skills/kami-ko
  test -f "$KAMI_SOURCE/SKILL.md"
  test ! -e "$KAMI_DEST" && test ! -L "$KAMI_DEST"
  mkdir -p "$(dirname "$KAMI_DEST")"
  mkdir "$KAMI_DEST"
  cp -R "$KAMI_SOURCE/." "$KAMI_DEST/"
)
```

Hermes는 `KAMI_DEST`를 선택한 프로필 홈의 `skills/kami-ko`로 지정한다. 해당 홈의 기존 `config.yaml`을 확인하고 새 프로필을 임의로 만들지 않는다.

### Windows PowerShell의 복사 예

```powershell
$KamiSource = "D:\받은패키지\kami-ko"
$KamiDest = Join-Path ([Environment]::GetFolderPath("UserProfile")) ".agents\skills\kami-ko"
if (-not (Test-Path "$KamiSource\SKILL.md")) { throw "Source is not a skill package." }
if (Test-Path $KamiDest) { throw "Existing destination is preserved." }
New-Item -ItemType Directory -Force (Split-Path $KamiDest) | Out-Null
New-Item -ItemType Directory $KamiDest -ErrorAction Stop | Out-Null
Get-ChildItem -LiteralPath $KamiSource -Force | Copy-Item -Destination $KamiDest -Recurse -ErrorAction Stop
```

Claude Code는 목적지의 `.agents`를 `.claude`로 바꾼다. Hermes는 실제 프로필 홈으로 지정한다. 각 호스트의 설치·로그인·파일 및 터미널 권한은 별도로 준비한다. 이 패키지가 호스트나 모델을 설치·인증하지 않는다.

## OS 준비

공통 도구는 [Rust/rustup](https://www.rust-lang.org/tools/install)(`>=1.85`, edition 2024), [uv](https://docs.astral.sh/uv/getting-started/installation/), [Node.js](https://nodejs.org/)(`>=20`: 20 LTS 또는 22+, Puppeteer 25.x는 22.12+ 권장, `node`·`npm` 포함)다. Linux/WSL은 C 링커와 `unzip`이 필요하며 Windows는 MSVC C++ Build Tools와 Windows SDK를 준비한다. `rustup` 설치 직후 현재 셸에 `cargo`가 보이지 않으면 Linux/WSL에서 `source "$HOME/.cargo/env"`를 실행해 세션 `PATH`에 반영한다. `node`·`npm`은 시스템(또는 `KAMI_NODE`)을 사용하되 문서 렌더용 Python 가상환경(`runtime/.venv`), npm 패키지(`runtime/node_modules`), Chromium(`runtime/browser-cache`)은 패키지 내부에 격리 설치한다.

Ubuntu 24.04+ / Debian 계열 / Ubuntu WSL2에서 관리자가 준비할 시스템 패키지 예:

```bash
sudo apt-get update
sudo apt-get install -y build-essential unzip fontconfig librsvg2-bin \
  libpango-1.0-0 libpangoft2-1.0-0 libcairo2 libharfbuzz-subset0 \
  libasound2t64 libatk-bridge2.0-0 libnss3 libgbm1
```

Ubuntu 22.04 (Jammy) / Ubuntu 22.04 WSL2에서는 `libharfbuzz-subset0`·`libasound2t64` 대신 `libharfbuzz0b`·`libasound2`를 사용한다:

```bash
sudo apt-get update
sudo apt-get install -y build-essential unzip fontconfig librsvg2-bin \
  libpango-1.0-0 libpangoft2-1.0-0 libcairo2 libharfbuzz0b \
  libasound2 libatk-bridge2.0-0 libnss3 libgbm1
```

이 명령은 참고용이며 설치기가 묵시적으로 실행하지 않는다. 최소 Linux 이미지에는 Chromium의 추가 공유 라이브러리가 필요할 수 있으며, `unzip`이 없으면 Puppeteer Chromium 압축 해제 단계에서 실패할 수 있다. 브라우저 오류의 누락 라이브러리를 확인한다.

Windows는 [MSYS2](https://www.msys2.org/)를 설치하고 **UCRT64 셸**에서 다음을 준비한다:

```bash
pacman -S mingw-w64-ucrt-x86_64-pango mingw-w64-ucrt-x86_64-librsvg mingw-w64-ucrt-x86_64-fontconfig
```

[WeasyPrint 공식 설치·DLL 안내](https://doc.courtbouillon.org/weasyprint/latest/first_steps.html)와 [librsvg 파일 목록](https://packages.msys2.org/packages/mingw-w64-ucrt-x86_64-librsvg)을 기준으로 한다. 설치 경로가 다르면 UCRT64의 실제 `bin`을 지정한다. MSYS2의 Python으로 venv를 만들지 않는다. `uv`가 `runtime/pyproject.toml`의 `requires-python = ">=3.12,<3.15"` 범위에서 관리형 Windows CPython을 설치한다.

## 의존성 설치와 실행

최종 패키지 root에서 실행한다. 초기 다운로드에 네트워크가 필요하다. 재실행은 전용 의존성 폴더만 동기화하며 원고·다른 프로젝트·프로필을 수정하지 않는다.

```bash
bash scripts/setup.sh
./target/release/kami-ko doctor
```

Windows PowerShell:

```powershell
& .\scripts\setup.ps1 -NativeBin "C:\msys64\ucrt64\bin"
$env:KAMI_NATIVE_BIN = "C:\msys64\ucrt64\bin"
$env:WEASYPRINT_DLL_DIRECTORIES = $env:KAMI_NATIVE_BIN
& .\target\release\kami-ko.exe doctor
```

조직의 실행 정책으로 차단되면 해당 정책에 맞게 서명·허용한다. 전역 ExecutionPolicy를 낮추지 않는다. 위 두 환경변수는 이후 **에이전트를 시작하는 프로세스에도** 적용해야 한다. 사용자 프로필을 설치기가 자동 수정하지 않는다.

설치기는 `cargo`·`uv`·`node`(>=20, 21 제외)·`npm`·네이티브 도구(`unzip`·`rsvg-convert`·`fc-match`)를 먼저 확인한다. 이어 `uv sync --project runtime`으로 `runtime/pyproject.toml`의 범위 의존성과 Python(`>=3.12,<3.15`)을 `runtime/.venv`에 설치하고, `npm install --prefix runtime --cache runtime/npm-cache`로 `runtime/package.json`의 범위 의존성을 `runtime/node_modules`에 설치한다. Chromium은 Puppeteer 설치 스크립트가 `runtime/browser-cache`에 별도로 받는다. 설치 과정에서 생성되는 `runtime/uv.lock`·`runtime/package-lock.json`은 `.gitignore`로 제외해 작업 트리를 깨끗하게 유지한다.

빌드는 `target/release`, runtime은 `runtime` 아래에 생성된다. Unix에서는 `fontconfig` 검색 경로를 `runtime/cache/fonts`(번들 TTF 심볼릭 링크)로 격리해 `assets/fonts/.uuid`가 생성되지 않도록 하며, `.gitignore`에도 `.uuid`를 제외한다. 개발 때는 `cargo test`, `cargo clippy --all-targets -- -D warnings`를 실행한다.

Git 배포에는 `.gitattributes`를 함께 포함한다. 텍스트는 LF로 체크아웃되고 TTF·PNG·PDF·Office 등 바이너리는 변환하지 않는다. 패키지 파일의 변경·유실 여부는 별도 해시 파일이 아니라 Git(`git status --porcelain`, `git diff`)으로 확인한다.

브라우저 sandbox는 기본 활성이다. 컨테이너 제약 때문에 `KAMI_BROWSER_NO_SANDBOX=1`로 검사했다면 그 사실과 `chromium_sandbox: false`를 결과에 남긴다. 그 조건의 결과를 sandbox 활성 또는 다른 OS의 네이티브 성공으로 기록하지 않는다. Word·PowerPoint 실화면은 파일 재파싱·PDF 검사와 별도로 확인한다.

출력 폴더는 패키지 밖의 사용자 작업공간을 권장한다. 임의 작업 디렉터리에서 실행 파일의 절대경로를 호출할 수 있다. 실행 파일만 다른 곳에 놓았다면 `--root /설치된/kami-ko`를 명시한다. 특정 Node 바이너리를 쓰려면 `KAMI_NODE`를 지정할 수 있다. 실행 시 패키지 경로가 해소되므로 개발 머신의 절대경로를 설정에 복사하지 않는다.

## 실패 후 재개

첫 실패의 stderr와 단계를 확인한다.

- **`cargo` 누락**: `rustup`을 방금 설치했다면 Linux/WSL에서 `source "$HOME/.cargo/env"`를 실행하거나 Windows에서 새 PowerShell 세션을 연 뒤 재시도한다.
- **Node 버전 오류**: Node.js 20 LTS 또는 22+(Puppeteer 25.x는 22.12+ 권장)를 설치하거나 호환 바이너리를 `KAMI_NODE`로 지정한다.
- **Puppeteer Chromium 설치·압축 해제 실패**: Linux/WSL에서 `unzip` 설치 여부를 확인한다. 불완전한 `runtime/browser-cache` 폴더가 남았다면 확인 후 다른 이름으로 이동해 보존하고 `setup.sh`/`setup.ps1`을 다시 실행한다.
- **폴더 이동 뒤 venv 오류**: 기존 의존성 폴더를 다른 프로젝트에서 빌려오지 말고 `runtime/.venv`를 따로 보존한 뒤 setup으로 재생성한다.

setup 성공 후 `doctor`, 예제 렌더, `inspect`, `browser-check`를 순서대로 확인한다.
