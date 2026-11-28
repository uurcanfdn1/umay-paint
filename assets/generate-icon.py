"""Regenerate the Windows icon from the committed Umay Paint PNG (Windows only)."""

from pathlib import Path
import subprocess


def main() -> None:
    script = Path(__file__).with_name("generate-icon.ps1")
    subprocess.run(
        ["powershell.exe", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(script)],
        check=True,
    )


if __name__ == "__main__":
    main()
