"""Opt in to verified WinRust file and task tools. Never run the system installer."""
import argparse
from hashlib import sha256
import os
from pathlib import Path
import stat
import tempfile
from urllib.request import urlopen

VERSION = "v0.9.0"
RELEASE = "https://github.com/HuhDept/WinRust/releases/download/v0.9.0/WinRust.exe"
LICENSE = ("https://raw.githubusercontent.com/HuhDept/WinRust/"
           "b2ee254914cfebaad4c1947e008626592fca28b8/LICENSE-MIT")
PACKAGE_BYTES = 49_447_424
PACKAGE_SHA = "4fe374a3b960cc1a7d1cdcf80cecb418960c457b2ee693be333e57c7cb8ec55d"
# The upstream launcher embeds these PE files verbatim in its static PAYLOAD.
# Offsets apply only to the exact package above. Pin each payload independently.
TOOLS = {
    "rs-files.exe": (32427272, 4445696, "073054eaecc4f1ba30c75ef42ff36abaaefd74726250fa39139102a665f89940"),
    "rtaskmgr-win32.exe": (9044744, 2074624, "8689187b076dd480bc3f4c5661bc5b7f8cc978feb8cb42f7fa979c424faec16a"),
}


def checked(data: bytes, size: int, digest: str) -> bytes:
    if len(data) != size or sha256(data).hexdigest() != digest:
        raise ValueError("Unexpected WinRust length or SHA-256. No update made.")
    return data


def fetch(url: str, size: int) -> bytes:
    with urlopen(url, timeout=60) as response:
        return response.read(size + 1)


def ordinary(path: Path) -> bool:
    info = path.lstat()
    return not (stat.S_ISLNK(info.st_mode) or
                getattr(info, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT)


def stage(dest: Path, files: dict[str, bytes]) -> None:
    if os.path.lexists(dest):
        if (ordinary(dest) and dest.is_dir() and
                {p.name for p in dest.iterdir()} == set(files) and
                all(ordinary(dest / name) and (dest / name).is_file()
                    and (dest / name).stat().st_size == len(data)
                    and (dest / name).read_bytes() == data for name, data in files.items())):
            return
        raise FileExistsError("Unexpected files at destination. Refusing to overwrite.")
    with tempfile.TemporaryDirectory(dir=dest.parent) as temp:
        staging = Path(temp) / "tools"
        staging.mkdir()
        for name, data in files.items():
            (staging / name).write_bytes(data)
        staging.rename(dest)


def install(root: Path, package: Path | None) -> None:
    if package:
        with package.open("rb") as source:
            data = source.read(PACKAGE_BYTES + 1)
    else:
        data = fetch(RELEASE, PACKAGE_BYTES)
    payload = checked(data, PACKAGE_BYTES, PACKAGE_SHA)
    files = {name: checked(payload[start:start + size], size, digest)
             for name, (start, size, digest) in TOOLS.items()}
    files["LICENSE-MIT"] = checked(fetch(LICENSE, 1062), 1062,
                                  "630c5cccefd2caa9ba80491e656994311e636fa7a9cabedcc904b56a2a80aef3")
    stage(root / "tools", files)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--package", type=Path, help="Local copy of WinRust.exe v0.9.0 x64")
    args = parser.parse_args()
    if os.name != "nt":
        parser.error("WinRust tools require Windows.")
    try:
        root = Path(os.environ["LOCALAPPDATA"])
        for name in ("Dock4Win", "WinRust", VERSION):
            root = root / name
            root.mkdir(exist_ok=True)
            if not ordinary(root):
                raise ValueError("Refusing to install through a filesystem link.")
        install(root, args.package)
    except (OSError, KeyError, ValueError) as error:
        parser.exit(1, f"WinRust setup stopped: {error}\n")
    print(f"Verified WinRust {VERSION} file manager, search and Task Manager in {root / 'tools'}")


if __name__ == "__main__":
    main()
