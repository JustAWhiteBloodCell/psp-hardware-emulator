"""Runs the programs of the firmware suite, and stops all of them together."""
import signal
import subprocess
import threading


class Stopped(Exception):
    pass


class Programs:
    """Each program has its own output, so the outputs do not mix."""

    def __init__(self):
        self.lock = threading.Lock()
        self.running = set()
        self.is_stopped = False

    def run(self, command, environment):
        """Give the exit code and the text."""
        # No program can start between the stop of the others and the end of the suite.
        with self.lock:
            if self.is_stopped:
                raise Stopped
            program = subprocess.Popen(command, env=environment, text=True, errors="replace",
                                       stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
            self.running.add(program)
        text, _ = program.communicate()
        with self.lock:
            self.running.remove(program)
        return program.returncode, text

    def stop(self):
        with self.lock:
            self.is_stopped = True
            for program in self.running:
                program.kill()


def handle_termination():
    """Let SIGTERM do the same as Ctrl+C. Python ignores the `finally` blocks without this."""
    signal.signal(signal.SIGTERM, signal.default_int_handler)
