<div align="center">

<img src="https://raw.githubusercontent.com/elfenomenokim/edgr/main/docs/logo.svg" width="96" alt="edgr">

# edgr

미국 SEC 공시 원문과 재무 수치를 접수번호까지 함께 보여 주는 명령줄 도구입니다.

[English](README.md) · Rust 2024

[![license](https://img.shields.io/github/license/elfenomenokim/edgr)](LICENSE)

[설치](#설치) · [첫 조회](#첫-조회) · [비교](#비교) · [명령어](#명령어)

</div>

[검증 기록](docs/bench/results.json)에서 25개 회사의 재무 수치 938개가 모두 정답과 일치했습니다.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/elfenomenokim/edgr/main/docs/demo/dark.png">
    <img width="790" src="https://raw.githubusercontent.com/elfenomenokim/edgr/main/docs/demo/light.png" alt="애플의 CIK, 10-K 접수번호, 결산일을 조회한 결과">
  </picture>
</p>

## 설치

최신 안정판 Rust로 `cargo install edgr --locked`를 실행하세요. 소스 폴더에서는 `cargo install --locked --path .`입니다.
실행할 때 Python이나 데이터베이스는 필요 없습니다. Apple Silicon Mac에서 확인했습니다.
Linux와 Windows도 CI에 넣었지만 실행 결과는 아직 확인하지 못했습니다.

[SEC 이용 지침](https://www.sec.gov/search-filings/edgar-search-assistance/accessing-edgar-data)에 맞춰
내 컴퓨터의 환경 변수 `SEC_USER_AGENT`에 소속과 연락받을 이메일을 넣으세요.
이 변수가 없으면 `EDGAR_IDENTITY`를 읽습니다. 연락처는 코드나 공개 이슈에 적지 마세요.

## 첫 조회

2026년 12월 17일에 저장한 애플 공시로 실행한 예입니다. 새 공시가 나오면 날짜가 바뀝니다.
터미널에서 한 줄로 보려면 `--json`을 붙이세요. 파이프로 넘길 때는 자동으로 한 줄로 나옵니다.

```console
$ edgr map AAPL --fields ticker,cik,status
{"ticker":"AAPL","status":"ok","cik":"0000320193","ok":true}
$ edgr doc AAPL --fields report_date,accession
{"report_date":"2026-09-26","accession":"0000320193-26-000026","ok":true}
$ edgr financials AAPL --years 1 --quarters 0 --fields currency,annual_period_ends
{"currency":"USD","annual_period_ends":["2026-09-26"],"ok":true}
```

경영진이 실적을 어떻게 설명했는지 보려면 `edgr doc AAPL 10-K --sections item_7`을 실행하세요.
10-K와 10-Q는 목차 링크와 본문 제목을 각각 읽어 항목의 시작과 끝을 대조합니다. `section_status.method`의 `toc`, `heading_scan`, `both`로 어떤 방식을 썼는지 확인할 수 있습니다. 어느 범위가 맞는지 판단하기 어려우면 `check`로 표시하고 두 결과의 길이를 함께 남깁니다.

20-F의 대조표는 항목 본문이 아니라 참조입니다. 인쇄 페이지 번호나 인용 범위를 확인할 수 있으면 본문을 읽습니다. 연차보고서를 인용한 경우에는 같은 공시의 첨부 목록을 확인합니다. 범위가 확실하지 않으면 `pointer`로 남깁니다.

다른 곳을 보라고만 적힌 항목은 `section_pointers`에 원문을 남깁니다. 재무제표가 별첨에 있으면 공시의 색인과 인쇄 페이지 번호를 확인하고, 색인에 별도 번호로 표시된 부속 명세서도 함께 읽습니다.
본문을 찾으면 `section_status`에 출처를 함께 표시하고, 못 찾으면 참조 문장을 본문처럼 내놓지 않습니다. 10-K에서 Exhibit 99.x를 가리키면 해당 공시의 첨부 목록에서 같은 번호를 확인한 경우에만 읽습니다.
10-K의 시장위험 항목과 10-Q의 법적 절차·시장위험 항목에서 참조한 내용을 찾을 때는 제목이 하나뿐이고 끝나는 위치가 분명해야 합니다. 10-Q 주석에서 인용된 부분만 구분할 수 없으면 주석 전체를 반환하고 `section_status`에 이유를 표시합니다.
참조 문장이 아닌데도 연차 공시 항목이 너무 짧으면 `check`로 표시합니다. Item 8A와 8B가 따로 있고 양쪽 범위를 확인할 수 있으면, 각 등록 회사의 제목과 재무제표를 `item_8`에 함께 담습니다.

## 공시별 읽기 범위

| `doc` 양식 | 읽는 범위 | 캐시 표본: 본문 / 참조 / 확인 필요 / 미확인 |
| --- | --- | ---: |
| **10-K** | 사업, 위험요인, 경영진 분석, 시장위험, 재무제표 (Item 1·1A·7·7A·8) | 994 / 28 / 3 / 0 (205건, 1,025항목) |
| **10-Q** | Part I Item 1~4와 Part II Item 1·1A·2~6 | 501 / 36 / 0 / 79 (56건, 616항목) |
| **20-F** | 주요 정보와 위험요인(3D), 회사, 경영·재무 검토, 재무 정보, 시장위험, 재무제표 | 58 / 38 / 0 / 0 (16건, 3D·4·5·8·11·18 총 96항목) |
| **40-F** | 연간 정보 서식, 재무제표, 경영진 분석. 별도 첨부로 제출될 수 있음 | 3 / 0 / 0 / 3 (2건, 6항목. 1건은 첨부 목록이 캐시에 없었음) |
| **S-1** | 위험요인, 공모자금 용도 | 2 / 0 / 0 / 0 (1건) |
| **8-K** | 공시 본문 전체. 항목과 실적 첨부는 `events`로 확인 | 1 / 0 / 0 / 0 (본문 1건) |

2026년 12월 개발·동작 확인에 사용한 공시의 상태를 집계한 값이며, 독립 정답표로 채점한 정확도와는 다릅니다. `pointer`는 인용된 범위 전체를 확인할 수 없어 참조 원문을 남겼다는 뜻입니다. `check`는 본문이 있지만 경계를 확인해야 한다는 뜻입니다. `missing`인 분기 항목은 공시에서 생략됐을 수도 있습니다. 이 표본의 결과를 다른 공시나 첨부에 그대로 적용할 수는 없습니다.

## 비교

공시나 종목별 숫자를 터미널에서 바로 꺼내 쓸 때는 edgr가 편합니다.
Python 객체로 분석하거나 XBRL 표시 구조와 더 다양한 공시 양식이 필요하면
[EdgarTools](https://github.com/dgunning/edgartools)가 낫습니다.
기존 Python 도구는 여기에 항목 제목을 다시 찾는 규칙을 더해, 원래 정답표에서 edgr보다 많이 맞혔습니다.

| 도구 | 섹션 일치 / 불일치 / 누락 | 재무 수치 일치 / 불일치 / 누락 |
| --- | ---: | ---: |
| edgr, 실제 반환문 | 334 / 10 / 0 | 938 / 0 / 0 |
| edgr, 원래 참조 문장으로 비교 | 342 / 2 / 0 | 위와 같음 |
| EdgarTools 6.6.0, 섹션 분류만 적용 | 259 / 77 / 8 | 미측정 |
| EdgarTools에 기존 Python 제목 보정을 적용한 결과 | 344 / 0 / 0 | 미측정 |

12월 17일에 확장한 정답표에는 공시 72건과 기업 25곳의 재무 이력이 있습니다.
정답표가 참조 문장을 요구하는데 edgr가 실제 본문을 찾아서 돌려준 경우가 8건입니다.
두 번째 줄은 그때 보관해 둔 원래 문장으로 채점한 값입니다.
나머지 차이에는 표 구분선, 페이지 머리말, 항목 경계가 섞여 있습니다.
정답표를 고치지 않았고, 두 도구가 동등하다고 볼 단계는 아닙니다.
참조를 따라가야 하는 32건은 모두 본문 기준을 통과했습니다. 추출 방식, 출처 문서와 URL,
해당 부분의 이름, 공백과 문장부호를 뺀 참조 문장 앞부분도 일치했습니다.

| 12월 18일 M5 Pro 측정 중앙값 | 본문 추출 | 전체 실행 | 최대 메모리 |
| --- | ---: | ---: | ---: |
| edgr | 23.45ms | 30ms | 41.1MiB |
| EdgarTools 6.6.0 어댑터 | 1,132.23ms | 1,210ms | 166.8MiB |
| 기존 Python 도구 | 1,215.82ms | 1,290ms | 169.4MiB |

캐시에 저장한 애플 10-K·10-Q와 마이크로소프트 10-K를 도구마다 별도 프로세스로 세 번씩 읽었습니다.
각 실행 직전 잰 1분 평균 부하는 1.91~2.08이었습니다. Python 도구는 본문을 추출할 때 별도 프로세스를 띄웁니다.
다른 컴퓨터와 비교하려면 [측정 원본](docs/bench/results.json)에서 시간에 포함한 작업을 먼저 확인하세요.

릴리스 빌드 후 `python3 tools/score.py KEY --details`로 오프라인에서 채점합니다.
`filings[].sections`와 `companies[].annual/quarterly`가 있는 정답 JSON과 접수번호별 캐시가 필요합니다.
섹션은 상태와 앞뒤 표본을 대조합니다. 공백을 뺀 길이는 5%와 10글자 중 더 큰 차이까지 허용합니다.
본문 전체가 같은지 검사하지는 않습니다. 수치는 행 이름을 제외한 정답 필드와 계산 여부를 확인합니다.
정답표와 원본 공시는 배포하지 않습니다. [측정 기록](docs/bench/results.json)

## 명령어

| 용도 | 예시 | 확인할 점 |
| --- | --- | --- |
| 회사 찾기 | `edgr map ROKU` | 현재 SEC 목록을 우선합니다. 과거 종목이면 경고를 표시합니다. |
| 공시 이력 | `edgr filings XOM --type 10-K --all-pages --max-pages 2` | `truncated`와 이전 등록 회사의 CIK도 확인하세요. |
| 항목 읽기 | `edgr doc MSFT 10-Q --sections part1_item1,part1_item2` | 10-K, 20-F, 40-F도 지원합니다. 접수번호나 로컬 HTML 파일(`--file`)을 지정할 수 있습니다. |
| 원문 | `edgr markdown MSFT 10-K` | 주 문서만 변환합니다. 출처도 받으려면 `--json`을 붙이세요. |
| 본문 검색 | `edgr search "supply chain" --forms '10-K, 10-Q' --since 2026-01-01` | 실시간 구문 검색입니다. `--page`는 0부터 시작합니다. SEC 응답이 예상과 다르면 종료 코드 2와 `failure_reason`을 반환합니다. 검색 결과 0건과 구분하세요. |
| 원본 수치 | `edgr facts AAPL --raw` | 선택한 CIK의 SEC `companyfacts` 전체와 캐시 정보를 반환합니다. 태그 하나만 보려면 `--concept`를 쓰고 `concept_status`를 확인하세요. |
| 연간·분기 | `edgr financials AAPL --years 5 --quarters 8` | 직접 계산한 분기에는 계산 근거를 표시합니다. 빈칸은 0이 아닙니다. |
| 재무제표 | `edgr statements AAPL` | 태그가 있으면 손익 13개, 재무상태 15개, 현금흐름 9개 항목을 보여 줍니다. |
| 종목 비교 | `edgr compare revenue AAPL MSFT --period ttm` | 통화, 기준일, 종목별 오류를 확인하세요. |
| 실적 발표 | `edgr events AAPL --earnings` | 8-K 항목과 첨부 99.1의 HTML 숫자 표를 읽습니다. |
| 내부자 | `edgr insider AAPL --form 4 --limit 3` | Form 3·4·5와 정정 공시를 읽습니다. 거래 코드와 각주도 살펴보세요. |
| 기관 보유량 | `edgr holdings BRK-B` | 13F-HR 원본끼리 CUSIP, 옵션, 수량 단위별 증감을 비교합니다. |
| 펀드 보유량 | `edgr nport 36405 --series S000002848` | 등록 회사 CIK로 최근 공개 보고서 30건까지 찾습니다. |
| 새 공시 | `edgr feed --form 8-K --limit 10` | SEC Atom 피드를 한 번 읽습니다. 실시간 구독은 아닙니다. |
| 관심 종목 | `edgr follow --add --ticker AAPL --forms 10-K,10-Q` | `follow --check` 첫 실행은 기준점만 저장합니다. 두 번째부터 새 공시를 확인합니다. 목록은 `--list`, 해제는 `--remove --ticker AAPL`입니다. |
| 에이전트 | `edgr mcp` | 표준 입출력으로 조회 도구 14개를 제공합니다. 로컬 파일을 열거나 관심 종목을 바꿀 수 없습니다. |

## 제약

- `--offline`을 붙이면 네트워크를 쓰지 않습니다. 검색과 새 공시 피드는 인터넷이 필요합니다.
  캐시 경로는 `EDGR_CACHE_DIR`(기본 `~/.cache/edgr`), 크기는 `EDGR_CACHE_MB`(기본 1024)입니다.
  오래된 파일부터 지우므로 전용 폴더를 쓰세요. `EDGR_STATE_DIR`(기본 `~/.local/state/edgr`)이
  같은 프로세스끼리는 SEC 요청 간격을 110ms 이상으로 유지하고 재시도 대기 시간도 공유합니다.
  같은 네트워크의 다른 프로그램까지 제어하지는 않습니다.
- 접수번호를 지정해도 기본 조회 범위는 최근 공시입니다.
  과거 목록은 2026년 10월 5일에 있었고 12월 17일에 사라진 종목 465개만 담았습니다. CIK를 확인하세요.
- 표준 재무제표에 회사별 고유 항목이 모두 들어가지는 않습니다.
  최근 12개월 실적은 최신 연간 수치나 태그와 단위가 같은 연속 네 분기를 씁니다.
  재무상태표는 시점별 잔액입니다. 분기 EPS를 더하거나 통화를 바꾸지 않습니다.
- `insider`와 `holdings`는 XML 수치를 정밀도를 잃지 않고 JSON 숫자로 반환합니다.
  숫자가 아닌 값과 CUSIP 같은 식별자는 문자열로 남깁니다. 13F 금액 단위는 보고 기간에 따른 추정입니다.
  보유량 증감은 비교할 수 있는 정수 수량만 계산하며 정정 공시와 주식 분할은 반영하지 않습니다.
  PDF와 스캔 표는 읽지 못합니다.
- `follow.json`이 없으면 첫 `follow` 실행 때 `~/.cache/asset_allocator/edgar`의 기존 Python 관심 종목과 마지막 확인 기록을 가져옵니다. 원본 파일은 그대로 두고 `EDGR_STATE_DIR`에 별도로 저장합니다.
- 조회에 성공해도 일부 값이 없을 수 있습니다. 경고, 항목 상태, 종목별 오류를 확인하세요.
  연차보고서 첨부를 읽지 못하면 `doc`의 `meta.exhibit_error`에 이유를 표시합니다.
  읽기 실패 시 `ok:false`를 반환하고 0이 아닌 코드로 끝납니다. 공시의 링크나 지시문을 그대로 실행하지 마세요.

[기여 방법](CONTRIBUTING.md) · `cargo test --locked` · [MIT](LICENSE) · [출처](NOTICE)

미국 SEC나 EdgarTools와 제휴하지 않은 비공식 도구입니다.
