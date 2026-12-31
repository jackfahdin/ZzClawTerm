<p align="center">
  <img src="../static/img/zzclawterm.svg" alt="" width="88" height="88">
</p>

<h1 align="center">ZzClawTerm</h1>

<p align="center">Windows, macOS, Linux용 네이티브 터미널 및 원격 연결 관리 도구</p>

<p align="center">
  <a href="https://jackfahdin.github.io/en/projects/zzclawterm/">프로젝트 홈페이지</a> ·
  <a href="https://github.com/jackfahdin/ZzClawTerm/releases/latest"><strong>안정 버전 다운로드</strong></a> ·
  <a href="./en/docusaurus-plugin-content-docs/current/intro.md">사용 설명서(영어)</a> ·
  <a href="./en/docusaurus-plugin-content-docs/current/getting-started/upgrade.md">업데이트 및 복원</a> ·
  <a href="https://github.com/jackfahdin/ZzClawTerm/issues">문제 신고</a>
</p>

<p align="center">
  <a href="../../README.md">简体中文</a> · <a href="./README.en.md">English</a> · <a href="./README.zh-TW.md">繁體中文</a> · <a href="./README.ja.md">日本語</a> · <strong>한국어</strong> · <a href="./README.fr.md">Français</a> · <a href="./README.pt-BR.md">Português (Brasil)</a> · <a href="./README.ru.md">Русский</a>
</p>

ZzClawTerm은 Rust와 GPUI로 개발한 데스크톱 앱입니다. 로컬 터미널과 SSH 세션을 나란히 열고 원격 파일을 편집하거나 프로세스와 Docker 컨테이너를 관리할 수 있습니다. 시리얼 장치와 원격 데스크톱에도 연결할 수 있습니다.

## 다운로드 및 설치

[최신 안정 버전](https://github.com/jackfahdin/ZzClawTerm/releases/latest)에서 운영 체제와 CPU에 맞는 설치 파일을 선택하세요.

<table>
  <thead>
    <tr><th>운영 체제</th><th>설치 파일</th><th>용도</th></tr>
  </thead>
  <tbody>
    <tr><td rowspan="3" align="center"><strong>Windows</strong></td><td align="center"><code>-setup.exe</code></td><td>일반 설치</td></tr>
    <tr><td align="center"><code>_portable.zip</code></td><td>압축을 풀어 사용하는 포터블 버전</td></tr>
    <tr><td align="center"><code>.msi</code></td><td>모든 사용자용 설치 (안정 버전만 제공)</td></tr>
    <tr><td rowspan="2" align="center"><strong>macOS</strong></td><td align="center"><code>_arm64.dmg</code></td><td>Apple Silicon (M 시리즈)</td></tr>
    <tr><td align="center"><code>_x64.dmg</code></td><td>Intel 프로세서</td></tr>
    <tr><td rowspan="3" align="center"><strong>Linux</strong><br><sub>glibc 2.35+</sub></td><td align="center"><code>.deb</code></td><td>Ubuntu 22.04 이상, Debian 12 이상</td></tr>
    <tr><td align="center"><code>.rpm</code></td><td>Fedora, openSUSE</td></tr>
    <tr><td align="center"><code>.AppImage</code></td><td>실행 권한을 부여한 후 바로 실행</td></tr>
    <tr><td rowspan="2" align="center"><strong>Linux</strong><br><sub>glibc 2.31</sub></td><td align="center"><code>_glibc231.deb</code></td><td>Ubuntu 20.04 등을 위한 호환 버전</td></tr>
    <tr><td align="center"><code>_glibc231.tar.gz</code></td><td>포터블 호환 버전</td></tr>
  </tbody>
</table>

- **아키텍처**: Windows와 Linux에서 64비트 Intel 또는 AMD 프로세서는 `x64`, 64비트 ARM 프로세서는 `arm64`를 선택하세요.
- **Windows**: 설치하려면 `-setup.exe`를 실행하세요. 포터블 버전은 `_portable.zip`의 압축을 풀고 `ZzClawTerm.exe`를 실행하세요. 데이터는 `data/`에 저장됩니다.
- **macOS**: `.dmg`를 열고 ZzClawTerm을 응용 프로그램 폴더로 옮기세요.
- **Linux 호환 버전**: 파일명에 `glibc231`이 포함된 파일을 선택하세요. 포터블 버전은 압축을 푼 후 `./start-zzclawterm.sh`로 실행하세요. 설정은 일반 버전과 별도로 저장됩니다.

> **0.2.x에서 0.3.x으로 업그레이드**: 설정과 키를 백업하고 앱을 종료한 후 수동으로 설치하세요. Windows 포터블 버전은 기존 `data/` 폴더를 유지하고 나머지 프로그램 파일을 모두 교체하세요.

## 시작하기

- **새 연결**에서 SSH를 선택하고 호스트, 포트, 사용자 이름과 인증 정보를 입력하세요. 연결을 저장하지 않으려면 **임시 SSH**를 사용하세요.
- 터미널 옆에 SFTP 파일 브라우저를 열고 로컬 편집기에서 저장한 변경 사항을 서버에 올릴 수 있습니다. 화면을 분할하면 여러 세션의 출력을 비교할 수 있습니다.
- Mosh, Eternal Terminal, Telnet, 점프 호스트와 SSH 포트 전달을 지원합니다. 반복 작업은 매크로나 ZzClawScript로 자동화할 수 있습니다.
- 독립 SFTP 연결이나 FTP/FTPS로 파일을 전송하고 모니터링 대시보드에서 여러 호스트를 비교할 수 있습니다. 내장 브라우저는 Windows와 일반 Linux 버전에서 Browser 구성 요소를, macOS에서 WKWebView를 사용합니다.
- AI 도우미로 터미널 출력을 해석하고 명령을 제안받을 수 있습니다. 암호화된 `.zz` 백업을 내보낼 때 파일 암호를 지정합니다. 마스터 암호를 설정하면 WebDAV, S3 호환 저장소 또는 GitHub Gist를 통해 선택한 데이터를 동기화할 수 있습니다.

## 선택 구성 요소와 X11

**플러그인**에서 RDP Builtin, VNC, SPICE, Android를 설치하고 업데이트하세요. [배포 페이지](https://github.com/jackfahdinfork/zzclawterm-plugins/releases)의 서명된 ZIP 파일을 그대로 가져올 수도 있습니다. Windows에서는 시스템 RDP를 직접 사용할 수 있습니다. Android MTP를 사용하면 USB 디버깅 없이 파일을 전송할 수 있습니다.

SSH 연결에서 X11 전달을 켜고 **설정 → X11**에서 로컬 디스플레이를 지정하세요. Windows x64는 ZzXsrv, macOS는 XQuartz, Linux는 Xorg 또는 Xwayland를 사용합니다.

## 소스에서 빌드

Git, rustup 및 [운영 체제별 개발 도구](./en/docusaurus-plugin-content-docs/current/development/setup.md)를 설치한 후 실행하세요.

```bash
git clone https://github.com/jackfahdin/ZzClawTerm.git
cd ZzClawTerm
cargo build --release --locked -p zzclawterm-app --bin zzclawterm
```

ZzClawTerm은 [NyaTerm](https://github.com/nyakang/nyaterm)을 기반으로 개발했으며 [Apache License 2.0](../../LICENSE)을 따릅니다.
