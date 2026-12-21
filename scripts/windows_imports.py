"""Check the direct DLL names of the four staged Windows executables."""
import os
from pathlib import Path
import subprocess
import sys


COMMON = {
    "advapi32.dll", "api-ms-win-core-synch-l1-2-0.dll", "bcrypt.dll",
    "bcryptprimitives.dll", "kernel32.dll", "ntdll.dll", "ws2_32.dll",
}
REVIEWED = {
    "complyph.exe": COMMON | {
        "combase.dll", "crypt32.dll", "dwmapi.dll", "gdi32.dll", "imm32.dll",
        "ole32.dll", "oleaut32.dll", "opengl32.dll", "shell32.dll",
        "uiautomationcore.dll", "user32.dll", "uxtheme.dll",
    },
    "complyph-ai-network.exe": COMMON | {"userenv.dll"},
    "complyph-reader.exe": COMMON | {"user32.dll"},
    # The Windows workspace build shares SQLite features with the public catalog.
    # Bundled OpenSSL uses the Windows root store and fatal-error window handling.
    "complyph-updater.exe": COMMON | {
        "combase.dll", "crypt32.dll", "shell32.dll", "user32.dll", "userenv.dll",
    },
}


def check_report(name, report):
    # Reject unrecognized output, including a new delay-load section, rather
    # than filtering out lines which do not end with ".dll".
    header = "Image has the following dependencies:"
    lines = [line.strip() for line in report.splitlines() if line.strip()]
    if lines.count(header) != 1 or lines.count("Summary") != 1:
        raise ValueError(f"{name}: incomplete DUMPBIN report")
    imports = {line.lower() for line in lines[lines.index(header) + 1:lines.index("Summary")]}
    if "kernel32.dll" not in imports or imports - REVIEWED[name]:
        raise ValueError(f"{name}: missing kernel32 or unreviewed imports {sorted(imports - REVIEWED[name])}")
    return sorted(imports)


def check_stage(stage):
    entries = {item.name.lower() for item in stage.iterdir()}
    executables = {name for name in entries if name.endswith(".exe")}
    if executables != REVIEWED.keys() or any(
        name.endswith((".dll", ".local", ".exe.manifest")) for name in entries
    ):
        raise ValueError("Unexpected Windows package root or missing executable")


def dumpbin():
    installer = Path(os.environ["ProgramFiles(x86)"]) / "Microsoft Visual Studio" / "Installer"
    result = subprocess.check_output([
        installer / "vswhere.exe", "-latest", "-products", "*", "-requires",
        "Microsoft.VisualStudio.Component.VC.Tools.x86.x64", "-utf8", "-find",
        "VC/Tools/MSVC/*/bin/Hostx64/x64/dumpbin.exe",
    ], encoding="utf-8-sig", timeout=30)
    tools = [Path(line) for line in result.splitlines() if line.strip()]
    if not tools or not tools[0].is_absolute() or not tools[0].is_file():
        raise ValueError("MSVC x64 DUMPBIN is required for packaging")
    return tools[0]


def main(stage):
    check_stage(stage)
    tool = dumpbin()
    for name in REVIEWED:
        report = subprocess.check_output(
            [tool, "/nologo", "/dependents", stage / name],
            env=dict(os.environ, VSLANG="1033"), timeout=60,
        )
        imports = check_report(name, report.decode("ascii", errors="replace"))
        print(f"{name}: {', '.join(imports)}")


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve(strict=True))
