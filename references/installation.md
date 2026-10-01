# 설치와 에이전트 연결

기준 대상은 x86_64 Windows 10/11, Ubuntu 24.04 계열 Linux, Ubuntu WSL2다. ARM64·macOS용 설치기는 제공하지 않는다. 지원 대상과 실제 검증 상태는 [README](../README.md)에서 구분한다.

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

공통 도구는 [Rust/rustup](https://www.rust-lang.org/tools/install)과 [uv](https://docs.astral.sh/uv/getting-started/installation/)다. Rust `1.98.1`과 C 링커가 필요하며 Windows는 MSVC C++ Build Tools와 Windows SDK를 준비한다. `rust-toolchain.toml`이 toolchain을 선택한다. 설치 도구는 PATH에서 찾되 문서 렌더용 Python과 Node는 패키지 내부에 별도로 설치한다.

Ubuntu 24.04 / WSL2에서 관리자가 준비할 시스템 패키지 예:

```bash
sudo apt-get update
sudo apt-get install -y build-essential curl xz-utils fontconfig librsvg2-bin \
  libpango-1.0-0 libpangoft2-1.0-0 libcairo2 libharfbuzz-subset0 \
  libasound2t64 libatk-bridge2.0-0 libnss3 libgbm1
```

이 명령은 참고용이며 설치기가 묵시적으로 실행하지 않는다. 최소 Linux 이미지에는 Chromium의 추가 공유 라이브러리가 필요할 수 있다. 브라우저 오류의 누락 라이브러리를 확인한다. OS 패키지 버전은 Cargo·uv·npm lock으로 잠기지 않는다.

Windows는 [MSYS2](https://www.msys2.org/)를 설치하고 **UCRT64 셸**에서 다음을 준비한다:

```bash
pacman -S mingw-w64-ucrt-x86_64-pango mingw-w64-ucrt-x86_64-librsvg mingw-w64-ucrt-x86_64-fontconfig
```

[WeasyPrint 공식 설치·DLL 안내](https://doc.courtbouillon.org/weasyprint/latest/first_steps.html)와 [librsvg 파일 목록](https://packages.msys2.org/packages/mingw-w64-ucrt-x86_64-librsvg)을 기준으로 한다. 설치 경로가 다르면 UCRT64의 실제 `bin`을 지정한다. MSYS2의 Python으로 venv를 만들지 않는다. uv가 Windows CPython 3.12를 별도로 설치한다.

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

설치기는 Node 24.15.0의 공식 아카이브와 SHA-256 목록을 내려받아 대조하고 npm을 포함한 배포를 푼다. 이는 전송 무결성 확인이지 독립 서명 검증이 아니다. uv가 Python 3.12와 `uv.lock`의 의존성을, npm이 `package-lock.json`의 의존성을 구성한다. Chromium도 Puppeteer가 선택한 빌드를 전용 캐시에 설치한다.

빌드는 `target/release`, runtime은 `runtime` 아래에 생성된다. 개발 때는 `cargo test --locked`, `cargo clippy --all-targets --locked -- -D warnings`를 실행한다. `verify-package`는 배포 파일 집합·크기·SHA-256을 대조한다. ko.5의 mode 정책은 Linux/WSL에서 실행 여부를 대조하고 umask에 따른 0644/0664, 0755/0775 차이는 허용한다.

Git 배포에는 `.gitattributes`를 함께 포함한다. 텍스트는 LF로 체크아웃되고 TTF·PNG·PDF·Office 등 바이너리는 변환하지 않는다. `verify-package` 실패 시 오류를 덮기 위해 설치 PC에서 `manifest`를 재생성하지 않는다. 올바른 버전의 원본과 파일·경로·실행 비트·줄바꿈을 대조한다. 현지 안내나 프로필에 맞춘 변경은 원본과의 차이 및 별도 manifest임을 명시한다.

브라우저 sandbox는 기본 활성이다. 컨테이너 제약 때문에 `KAMI_BROWSER_NO_SANDBOX=1`로 검사했다면 그 사실과 `chromium_sandbox: false`를 결과에 남긴다. 그 조건의 결과를 sandbox 활성 또는 다른 OS의 네이티브 성공으로 기록하지 않는다. Word·PowerPoint 실화면은 파일 재파싱·PDF 검사와 별도로 확인한다.

출력 폴더는 패키지 밖의 사용자 작업공간을 권장한다. 임의 작업 디렉터리에서 실행 파일의 절대경로를 호출할 수 있다. 실행 파일만 다른 곳에 놓았다면 `--root /설치된/kami-ko`를 명시한다. 실행 시 패키지 경로가 해소되므로 개발 머신의 절대경로를 설정에 복사하지 않는다.

## 실패 후 재개

첫 실패의 stderr와 단계를 확인한다. `runtime/node`가 불완전하면 검사 후 그 폴더만 별도 이름으로 보존하고 setup을 다시 실행한다. 기존 의존성 폴더를 다른 프로젝트에서 빌려오지 않는다. 폴더 이동 뒤 venv가 실패하면 `runtime/.venv`를 따로 보존한 뒤 setup으로 재생성한다. setup 성공 후 `doctor`, 예제 렌더, `inspect`, `browser-check`를 순서대로 확인한다.
