# 비교와 측정

[README](https://github.com/elfenomenokim/edgr/blob/main/README.ko.md) · [English](https://github.com/elfenomenokim/edgr/blob/main/docs/comparison.md) · [명령어와 제약](https://github.com/elfenomenokim/edgr/blob/main/docs/ko/commands.md)

## 다른 도구

- [EdgarTools](https://github.com/dgunning/edgartools): 파이썬 라이브러리입니다. 객체와 DataFrame, XBRL 표시 구조,
  더 많은 공시 양식, 자체 MCP 서버와 호스팅 서비스가 있습니다. 파이썬으로 분석한다면 이쪽이 낫습니다.
- [sec-edgar-mcp](https://github.com/stefanoamorelli/sec-edgar-mcp): Docker나 파이썬으로 띄우는 MCP 서버입니다.
  공시 항목, 재무제표, 내부자 거래를 읽습니다. edgr는 실행 파일 하나이고 터미널에서도 바로 씁니다.
- [sec-edgar-downloader](https://github.com/jadchaar/sec-edgar-downloader): 공시 파일을 내려받는 파이썬 패키지입니다.
  edgr는 파일을 읽어 수치와 본문을 돌려줍니다.

2026년 12월 26일 각 프로젝트 페이지에서 확인했습니다.

## 검증 표본

25개 회사의 재무 수치 938개가 [우리 검증 기록](https://github.com/elfenomenokim/edgr/blob/main/docs/bench/results.json)과 모두 일치했습니다.
정답표와 원본 공시는 배포하지 않아 같은 채점을 그대로 다시 돌릴 수는 없습니다.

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
다른 컴퓨터와 비교하려면 [측정 원본](https://github.com/elfenomenokim/edgr/blob/main/docs/bench/results.json)에서 시간에 포함한 작업을 먼저 확인하세요.

릴리스 빌드 후 `python3 tools/score.py KEY --details`로 오프라인에서 채점합니다.
`filings[].sections`와 `companies[].annual/quarterly`가 있는 정답 JSON과 접수번호별 캐시가 필요합니다.
섹션은 상태와 앞뒤 표본을 대조합니다. 공백을 뺀 길이는 5%와 10글자 중 더 큰 차이까지 허용합니다.
본문 전체가 같은지 검사하지는 않습니다. 수치는 행 이름을 제외한 정답 필드와 계산 여부를 확인합니다.
정답표와 원본 공시는 배포하지 않습니다. [측정 기록](https://github.com/elfenomenokim/edgr/blob/main/docs/bench/results.json)
