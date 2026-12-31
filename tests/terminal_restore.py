#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
# SPDX-License-Identifier: GPL-3.0-or-later
"""Start the app on a pseudo-terminal, signal it, and check it gave the terminal back.

Verifies: CLD-SRS-030

Usage: python3 tests/terminal_restore.py path/to/calendar
"""

import fcntl
import os
import pty
import select
import shutil
import signal
import struct
import sys
import tempfile
import termios
import time

LEFT_ALTERNATE_SCREEN = b"\x1b[?1049l"
MOUSE_OFF = b"\x1b[?1000l"


def read(fd, seconds, until=None):
    data, end = b"", time.time() + seconds
    while time.time() < end and not (until and until in data):
        if select.select([fd], [], [], 0.05)[0]:
            try:
                data += os.read(fd, 65536)
            except OSError:
                break
    return data


def check(binary, sig):
    home = tempfile.mkdtemp()
    env = {"HOME": home, "XDG_DATA_HOME": home, "CALENDAR_CONFIG": f"{home}/c.toml", "TERM": "xterm-256color", "PATH": os.environ["PATH"]}
    pid, fd = pty.fork()
    if pid == 0:
        os.execve(binary, [binary, "--db", f"{home}/cal.db"], env)
    try:
        fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", 40, 120, 0, 0))
        start = read(fd, 10, until=b"\x1b[?1049h")
        assert b"\x1b[?1049h" in start, "the app did not start"
        read(fd, 1)
        os.kill(pid, sig)
        tail = read(fd, 10, until=LEFT_ALTERNATE_SCREEN)
        assert LEFT_ALTERNATE_SCREEN in tail, f"{sig.name}: still on the alternate screen"
        assert MOUSE_OFF in tail, f"{sig.name}: mouse capture left on"
        _, status = os.waitpid(pid, 0)
        assert os.waitstatus_to_exitcode(status) == 0, f"{sig.name}: exit {status}"
    finally:
        try:
            os.kill(pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        shutil.rmtree(home, ignore_errors=True)


if __name__ == "__main__":
    for sig in (signal.SIGTERM, signal.SIGHUP):
        check(os.path.abspath(sys.argv[1]), sig)
    print("[OK] terminal restored after SIGTERM and SIGHUP")
