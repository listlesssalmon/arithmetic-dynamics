"""Shared paths and host information for the command-line tools."""
import os
from pathlib import Path
import platform

ROOT = Path(__file__).resolve().parents[1]


def processor_name():
    cpuinfo = Path("/proc/cpuinfo")
    if cpuinfo.is_file():
        for line in cpuinfo.read_text(encoding="utf-8").splitlines():
            if line.startswith("model name"):
                return line.split(":", 1)[1].strip()
    return os.environ.get("PROCESSOR_IDENTIFIER") or platform.processor() or platform.machine()
