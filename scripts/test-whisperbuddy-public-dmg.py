#!/usr/bin/env python3
"""Check the ad hoc build and print its checksum only on success."""

import plistlib
import sys

from whisperbuddy_dmg import main


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, plistlib.InvalidFileException):
        sys.exit("Public DMG check failed: unreadable package or build input")
