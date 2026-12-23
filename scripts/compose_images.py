"""`compose`가 옮긴 그림의 파생 파일 이름과 화소 크기 측정."""
import io
from pathlib import Path
import subprocess

from PIL import Image

FORMATS = {".png": "PNG", ".jpg": "JPEG", ".jpeg": "JPEG"}


def office_file(asset: Path) -> Path:
    """Office에 넣는 파일을 돌려준다. SVG는 Rust가 만든 PNG를 쓴다."""
    return asset.with_suffix(".png") if asset.suffix == ".svg" else asset


def screen_file(asset: Path) -> Path:
    """HTML에 넣는 파일을 돌려준다. SVG는 Rust가 글자를 경로로 바꾼 사본을 쓴다."""
    return asset.with_suffix(".print.svg") if asset.suffix == ".svg" else asset


def measure(path: Path) -> dict:
    """그림을 끝까지 해독해 `width`와 `height`를, 읽지 못하면 `error`를 돌려준다.

    SVG의 크기는 3배로 그린 PNG의 것이다. 호출자는 비율만 쓴다.
    """
    try:
        if path.suffix.lower() == ".svg":
            png = subprocess.run(["rsvg-convert", "-z", "3", path], capture_output=True, check=True, timeout=45).stdout
            source, expected = io.BytesIO(png), "PNG"
        else:
            source, expected = path, FORMATS[path.suffix.lower()]
        with Image.open(source) as image:
            image.load()
            if image.format != expected:
                return {"error": f"확장자와 다른 형식입니다: {image.format}"}
            return {"width": image.width, "height": image.height}
    except subprocess.CalledProcessError as error:
        return {"error": error.stderr.decode(errors="replace").strip()}
    except (OSError, subprocess.TimeoutExpired, Image.DecompressionBombError) as error:
        return {"error": str(error)}
