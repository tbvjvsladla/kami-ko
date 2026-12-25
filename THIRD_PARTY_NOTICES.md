# Third-Party Notices

`kami-ko`는 아래 오픈소스 소프트웨어, 시각화 지침, 글꼴 자산을 포함하거나 기반으로 합니다. 각 구성 요소의 원저작권과 라이선스 전문은 저장소 내 링크된 파일에 무수정 보존되어 있습니다.

## 1. Kami

- **저작권**: Copyright (c) 2026 Tw93
- **출처**: <https://github.com/tw93/Kami>
- **라이선스**: MIT License ([LICENSE](LICENSE))
- **비고**: `kami-ko`는 Kami를 fork하여 한국어·영어 장문 보고서 및 16:9 발표자료 생성 흐름에 맞게 선별·자동화한 파생 프로젝트입니다.

## 2. diagram-design

- **저작권**: Copyright (c) 2025 Cathryn Lavery
- **출처**: <https://github.com/cathrynlavery/diagram-design>
- **라이선스**: MIT License ([LICENSE.diagram-design](LICENSE.diagram-design))
- **비고**: 의미 기반 SVG 시각화 유형 및 구성 지침을 Kami 스타일로 재작성하여 참고·통합했습니다.

## 3. Pretendard

- **저작권**:
  - Copyright (c) 2021, Kil Hyung-jin (<https://github.com/orioncactus/pretendard>), with Reserved Font Name `'Pretendard'`
  - Copyright 2014-2021 Adobe (<http://www.adobe.com/>), with Reserved Font Name `'Source'`
  - Copyright (c) 2016 The Inter Project Authors (<https://github.com/rsms/inter>), with Reserved Font Name `'Inter'`
  - Copyright 2021 The M+ FONTS Project Authors (<https://github.com/coz-m/MPLUS_FONTS>), with Reserved Font Name `'M PLUS 1'`
- **라이선스**: SIL Open Font License, Version 1.1 ([assets/fonts/LICENSE](assets/fonts/LICENSE))
- **번들 자산**: `assets/fonts/Pretendard-*.ttf` (무수정 원본)

## 4. D2Coding

- **저작권**:
  - Copyright (c) 2015, NAVER Corporation (<https://www.navercorp.com>), with Reserved Font Name `D2Coding`
  - Copyright (c) 2015, NAVER Corporation (<https://www.navercorp.com>), with Reserved Font Name `D2Coding-Bold`
- **출처**: <https://github.com/naver/d2codingfont> / <https://github.com/naver/d2-coding-font> (`VER1.3.2` 표준 비합자 빌드)
- **라이선스**: SIL Open Font License, Version 1.1 ([assets/fonts/LICENSE.D2Coding](assets/fonts/LICENSE.D2Coding))
- **번들 자산**: `assets/fonts/D2Coding-Regular.ttf`, `assets/fonts/D2Coding-Bold.ttf` (무수정 원본)

## 5. 런타임 외부 의존성

Rust(`Cargo.lock`), Python(`runtime/pyproject.toml`, `runtime/uv.lock`), Node.js(`runtime/package.json`, `runtime/package-lock.json`)를 통해 설치되는 외부 패키지(WeasyPrint, Pygments, Pillow, PyMuPDF, python-docx, python-pptx, Pandoc, Puppeteer, MathJax, Mermaid 등)는 각 패키지의 라이선스를 따르며, 설치된 패키지 내 고지를 그대로 유지합니다.
