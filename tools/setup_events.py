"""Tell a person or the launcher app what the setup does. See docs/setup-events.md."""
import contextlib
import json
import os
import sys


class SetupError(Exception):
    """`code` is a fixed word for the app, and a person can start the `commands`.

    `values` are more values for the event of this code.
    """

    def __init__(self, text, code, commands=(), **values):
        super().__init__(text)
        self.code, self.commands, self.values = code, commands, values


class Terminal:
    """A person sees the output of the programs, so the steps give no text."""

    can_install = True

    def steps(self, steps):
        pass

    @contextlib.contextmanager
    def step(self, _name):
        yield

    def progress(self, done, of):
        pass

    def use_network(self, address, reason):
        print(f"The setup now uses the network. Address: {address}. Reason: {reason}", flush=True)

    def error(self, error, code, commands=(), **_values):
        print(f"start: {error}", *commands, sep="\n", file=sys.stderr)

    def ready(self, console):
        print(f"The console is ready: {console}")


class Events:
    """One line of JSON for each event. The app gives one line of JSON as the answer to `ask`."""

    can_install = False

    def __init__(self, out):
        self.out, self.current, self.network_permitted = out, None, False

    def write(self, event, **values):
        print(json.dumps({"event": event, **values}), file=self.out, flush=True)

    def steps(self, steps):
        self.write("steps", steps=[{"id": name, "text": text} for name, text in steps])

    @contextlib.contextmanager
    def step(self, name):
        self.current = name
        self.write("start", step=name)
        yield
        self.write("done", step=name)
        self.current = None

    def progress(self, done, of):
        self.write("progress", step=self.current, done=done, of=of)

    def use_network(self, address, reason):
        """Only the first use needs an answer. The end of the input is the same as no."""
        if self.network_permitted:
            return
        self.write("ask", id="network", text=reason, address=address)
        self.network_permitted = is_yes(sys.stdin.readline())
        if not self.network_permitted:
            raise SetupError("the setup cannot continue without the network", "refused")

    def error(self, error, code, commands=(), **values):
        self.write("error", step=self.current, code=code, text=str(error), commands=[*commands], **values)

    def ready(self, console):
        self.write("ready", console=str(console))


def is_yes(line):
    try:
        return json.loads(line) == {"answer": "yes"}
    except ValueError:
        return False


def take_output():
    """Give the standard output only to the events. All programs then write to the standard error."""
    events = os.fdopen(os.dup(sys.stdout.fileno()), "w")
    os.dup2(sys.stderr.fileno(), sys.stdout.fileno())
    return events
