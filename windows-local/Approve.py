"""Isolated one-command consent for the Xenode Ease Background client."""
import json
from pathlib import Path
import sys
import time

# PanelBrain uses Python isolated mode, which leaves the script folder off sys.path.
sys.path.insert(0, str(Path(__file__).resolve().parent))

from PySide6.QtCore import QTimer, Qt  # noqa: E402
from PySide6.QtWidgets import QApplication, QDialog, QDialogButtonBox, QLabel, QPlainTextEdit, QVBoxLayout  # noqa: E402

from ffdesk.common import icon  # noqa: E402
from ffdesk.theme import protect  # noqa: E402
from xenode_paths import ROOT  # noqa: E402


class Approval(QDialog):
    def __init__(self, name, summary, countdown):
        super().__init__(None, Qt.Window | Qt.WindowStaysOnTopHint)
        self.setWindowTitle("Xenode Ease approval")
        self.resize(420, 260)
        layout = QVBoxLayout(self)
        heading = QLabel(name)
        heading.setTextFormat(Qt.PlainText)
        layout.addWidget(heading)
        box = QPlainTextEdit()
        box.setPlainText("".join(c if c.isprintable() or c == "\n" else "?" for c in summary))
        box.setReadOnly(True)
        layout.addWidget(box)
        self.clock = QLabel()
        layout.addWidget(self.clock)
        buttons = QDialogButtonBox(QDialogButtonBox.Cancel)
        self.allow = buttons.addButton("Now", QDialogButtonBox.AcceptRole)
        buttons.accepted.connect(self.accept)
        buttons.rejected.connect(self.reject)
        buttons.button(QDialogButtonBox.Cancel).setDefault(True)
        layout.addWidget(buttons)
        self.start = time.monotonic()
        self.deadline = self.start + countdown
        self.timer = QTimer(self, interval=150, timeout=self.tick)
        self.timer.start()
        self.tick()
        buttons.button(QDialogButtonBox.Cancel).setFocus()
        protect(self)

    def tick(self):
        now = time.monotonic()
        self.allow.setEnabled(self.start + 0.8 < now < self.deadline)
        self.clock.setText(f"Denies in {max(0, int(self.deadline - now + .99))} s")
        if now >= self.deadline:
            self.reject()

    def accept(self):
        if self.start + 0.8 < time.monotonic() < self.deadline:
            super().accept()


if __name__ == "__main__":
    name, summary, nonce = json.load(sys.stdin)
    app = QApplication(sys.argv)
    app.setApplicationName("Xenode Ease")
    app.setWindowIcon(icon(None))
    try:
        options = json.loads((ROOT / "desk-settings.json").read_text("utf-8"))
        countdown = max(3, min(55, int(options.get("countdown", 15))))
    except (OSError, ValueError, AttributeError, TypeError):
        countdown = 15
    if Approval(name, summary, countdown).exec():
        print(nonce, flush=True)
