"""検査前のフレームは診断用に保持し、合格した画像だけを確定する。"""
import hashlib


def prepare_candidate(case_dir):
    # 親ランナーが準備した空の階層だけを受け入れ、単独実行では同じ構造を作る。
    candidate = case_dir / "candidate"
    diagnostics = candidate / "failure-diagnostics"
    for path, child in ((case_dir, candidate), (candidate, diagnostics), (diagnostics, None)):
        if path.is_symlink():
            raise FileExistsError(f"linked capture directory: {path}")
        path.mkdir(parents=True, exist_ok=True)
        if any(entry != child for entry in path.iterdir()):
            raise FileExistsError(f"capture directory is not fresh: {path}")
    return candidate


def png_dimensions(path, data):
    if len(data) < 24 or data[:8] != b"\x89PNG\r\n\x1a\n" or data[12:16] != b"IHDR":
        raise ValueError(f"invalid PNG: {path}")
    return int.from_bytes(data[16:20], "big"), int.from_bytes(data[20:24], "big")


def verify_png(path, expected_hash, viewport):
    data = path.read_bytes()
    actual_hash = hashlib.sha256(data).hexdigest()
    dimensions = png_dimensions(path, data)
    expected_dimensions = (viewport["width"], viewport["height"])
    if actual_hash != expected_hash or dimensions != expected_dimensions:
        raise ValueError(f"baseline mismatch: {path}")
    return {"path": str(path), "sha256": actual_hash, "dimensions": dimensions}


def publish_png(candidate, expected_hash, viewport):
    if candidate.parent.name != "candidate" or candidate.is_symlink():
        raise ValueError(f"invalid frame candidate: {candidate}")
    record = verify_png(candidate, expected_hash, viewport)
    destination = candidate.parent.parent / candidate.name
    candidate.rename(destination)
    return dict(record, path=str(destination))
