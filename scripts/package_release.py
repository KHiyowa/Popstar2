"""Build a Windows release archive and optional installer."""

import argparse
import platform
import re
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parent.parent


def package_version():
    manifest = (ROOT / "crates/kikyo/Cargo.toml").read_text(encoding="utf-8")
    match = re.search(r'^version\s*=\s*"([^"]+)"', manifest, re.MULTILINE)
    if not match:
        raise ValueError("Expected package version in crates/kikyo/Cargo.toml")
    return match.group(1)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--installer", action="store_true", help="also build a Windows installer")
    parser.add_argument("--iscc", default="ISCC.exe", help="path to the Inno Setup compiler")
    args = parser.parse_args()
    if platform.system() != "Windows":
        raise SystemExit("Build on Windows.")
    iscc = shutil.which(args.iscc) if args.installer else None
    if args.installer and not iscc:
        parser.error("Inno Setup 6 ISCC.exe was not found; pass its absolute path with --iscc")
    executable = "popstar.exe"
    version = package_version()
    output = ROOT / "artifacts" / "distribution"
    output.mkdir(parents=True, exist_ok=True)

    with TemporaryDirectory(dir=output) as temporary:
        work = Path(temporary)
        target = ROOT / "target"
        stage = work / "popstar"
        stage.mkdir()
        command = ["cargo", "build", "--locked", "--release", "-p", "popstar",
                   "--target-dir", str(target)]
        subprocess.run(command, cwd=ROOT, check=True)
        binary = target / "release" / executable
        shutil.copy2(binary, stage / executable)
        assets = (ROOT / "scripts/release-assets.txt").read_text(encoding="utf-8")
        for name in assets.splitlines():
            asset = Path(name)
            destination = stage / asset
            destination.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(ROOT / asset, destination)
        shutil.copytree(ROOT / "doc", stage / "doc")
        name = f"popstar-v{version}-windows-{platform.machine().lower()}"
        archive = shutil.make_archive(str(work / name), "zip", work, stage.name)
        destination = output / Path(archive).name
        Path(archive).replace(destination)
        print(destination)
        if iscc:
            setup_name = name + "-setup"
            subprocess.run(
                [iscc, f"/DStage={stage}", f"/DSetupName={setup_name}",
                 f"/DSetupOutput={work}", str(ROOT / "scripts/popstar.iss")],
                cwd=ROOT,
                check=True,
            )
            installer = output / f"{setup_name}.exe"
            (work / installer.name).replace(installer)
            print(installer)


if __name__ == "__main__":
    main()
