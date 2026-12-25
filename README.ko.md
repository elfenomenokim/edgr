<div align="center">

<img src="https://raw.githubusercontent.com/elfenomenokim/edgr/main/docs/logo.svg" width="96" height="96" alt="edgr">

# edgr

**미국 기업의 공시와 실적 숫자를 명령 한 줄로, 어느 공시에서 나왔는지와 함께.**

[English](https://github.com/elfenomenokim/edgr/blob/main/README.md) · [처음 쓰기](#처음-쓰기) · [명령어](https://github.com/elfenomenokim/edgr/blob/main/docs/ko/commands.md) · [비교](https://github.com/elfenomenokim/edgr/blob/main/docs/ko/comparison.md)

[![crates.io](https://img.shields.io/crates/v/edgr)](https://crates.io/crates/edgr) [![테스트](https://github.com/elfenomenokim/edgr/actions/workflows/tests.yml/badge.svg)](https://github.com/elfenomenokim/edgr/actions/workflows/tests.yml) [![라이선스](https://img.shields.io/github/license/elfenomenokim/edgr)](https://github.com/elfenomenokim/edgr/blob/main/LICENSE)

</div>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/elfenomenokim/edgr/main/docs/demo/dark.png">
    <img src="https://raw.githubusercontent.com/elfenomenokim/edgr/main/docs/demo/light.png" width="620" alt="명령 한 줄로 애플의 최근 12개월 매출을 XBRL 태그, 10-K 접수번호와 함께 받는 화면">
  </picture>
</p>

미국 상장사가 보고서를 올리는 SEC EDGAR를 터미널에서 읽습니다. 결과는 JSON이라 스크립트에 바로
넣을 수 있고, 클로드나 코덱스에 연결해 맡길 수도 있습니다. 가입이나 API 키는 필요 없습니다.

- `edgr compare revenue AAPL MSFT --period ttm`: 최근 12개월 매출은 어느 쪽이 더 컸지?
- `edgr doc AAPL 10-K --sections item_7`: 경영진은 지난 회계연도를 뭐라고 설명했지?
- `edgr insider AAPL --form 4 --limit 3`: 내부자가 최근에 신고한 거래(매매, 주식 보상, 옵션)는 뭐지?

## 다른 점

- **재무 수치에 출처가 붙습니다.** 공시 접수번호와 XBRL 태그가 함께 나오고, 계산해서 만든 분기는 무엇으로 계산했는지 보여 줍니다.
- **빈 곳을 숨기지 않습니다.** 없는 값을 0으로 바꾸지 않고, 확실하지 않은 본문에는 `check`(원문과 대조 필요)나 `pointer`(공시가 다른 곳을 가리킴)라고 표시합니다.
- **프로그램 하나면 됩니다.** 파이썬도 데이터베이스도 유료 데이터 서비스도 없이 SEC에서 직접 받아 와 저장해 둡니다.
- **에이전트에게 맡길 수 있습니다.** 조회 전용 MCP 도구 14개가 있습니다. 내 컴퓨터에는 edgr의 캐시와 상태 파일만 씁니다.

## 설치

[Rust](https://rustup.rs/)와 C 컴파일러가 필요합니다. 맥은 `xcode-select --install`, 리눅스는
배포판의 빌드 도구, 윈도우는 Visual Studio Build Tools의 'C++를 사용한 데스크톱 개발'입니다.
설치한 뒤에는 터미널을 새로 여세요.

```sh
cargo install edgr --locked
edgr --version
```

소스를 빌드하므로 잠시 걸리고, `edgr 0.1.1`처럼 버전이 나오면 끝입니다.

## 처음 쓰기

**1. SEC에 내가 누구인지 알립니다.** SEC는 요청마다 [이름과 이메일을 요구합니다](https://www.sec.gov/search-filings/edgar-search-assistance/accessing-edgar-data).
edgr는 이 값을 SEC에만 보냅니다. **내 이름과 이메일을 영문으로** 적으세요. 맥·리눅스는 첫 줄, PowerShell은 둘째 줄입니다.

```sh
export SEC_USER_AGENT="Gildong Hong you@example.com"
```

```powershell
$env:SEC_USER_AGENT = "Gildong Hong you@example.com"
```

그 터미널에서만 유지되고, 빠뜨리면 이 변수 이름을 알려 주며 멈춥니다.

**2. 숫자 하나를 물어봅니다.** 애플의 최근 12개월 매출입니다.

```sh
edgr compare revenue AAPL --period ttm
```

전체 결과는 맨 위 그림과 같습니다. 그중 금액과 출처는 이 줄들입니다.

```json
"value": 478834000000,
"start": "2025-09-28",
"end": "2026-09-26",
"tag": "RevenueFromContractWithCustomerExcludingAssessedTax",
"form": "10-K",
"accession": "0000320193-26-000026",
```

`value`와 `accession`이 보이면 성공입니다. 둘 다 애플이 새 공시를 내면 바뀝니다. 그 공시를 직접 열어 보려면 주소를 받으세요.

```sh
edgr doc AAPL 10-K --accession 0000320193-26-000026 --fields filing_url
```

**3. Claude Code나 Codex가 있다면 연결합니다.** 내 이름과 이메일을 넣어 쓰는 도구의 줄을 실행하고, 새 세션을 여세요.

```sh
claude mcp add --scope user edgr -e SEC_USER_AGENT="Gildong Hong you@example.com" -- edgr mcp
codex mcp add edgr --env SEC_USER_AGENT="Gildong Hong you@example.com" -- edgr mcp
```

그리고 "애플과 마이크로소프트의 최근 12개월 매출을 비교하고 근거 공시를 알려 줘"라고 시키면 됩니다.

## 알아 둘 것

- 돈이 걸린 판단 전에는 숫자를 원문 공시와 대조하세요. 투자 조언이 아닙니다.
- 표준 재무제표에는 골라 둔 XBRL 항목만 담깁니다. 회사 고유 항목은 빠질 수 있고, 환율 환산은 하지 않습니다.
- 항목의 시작과 끝을 잘못 자를 수 있고, PDF나 스캔한 표는 읽지 못합니다.
- 받은 공시는 `~/.cache/edgr`(윈도우는 사용자 폴더 아래)에 최대 1GB까지 저장하고 오래된 것부터 지웁니다.
- 공시 본문에 적힌 지시나 링크를 에이전트가 그대로 따르게 두지 마세요.

[전체 명령과 제약](https://github.com/elfenomenokim/edgr/blob/main/docs/ko/commands.md) · [바뀐 점](https://github.com/elfenomenokim/edgr/blob/main/CHANGELOG.md) · [기여](https://github.com/elfenomenokim/edgr/blob/main/CONTRIBUTING.md) · [보안 신고](https://github.com/elfenomenokim/edgr/blob/main/SECURITY.md)

---

공시에서 숫자를 옮겨 적는 시간이 줄었다면 별 하나 눌러 주세요. 같은 일을 하는 사람이 찾는 데 도움이 됩니다.
잘못 읽는 공시가 있으면 접수번호를 적어 [이슈](https://github.com/elfenomenokim/edgr/issues)로 알려 주세요(이메일은 적지 마세요).

[MIT](https://github.com/elfenomenokim/edgr/blob/main/LICENSE) · [출처](https://github.com/elfenomenokim/edgr/blob/main/NOTICE) · 미국 SEC나 EdgarTools와 관계없는 비공식 도구입니다.
