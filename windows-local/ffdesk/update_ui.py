"""Run checks off the tray thread and let the user choose when to restart."""
import os
import sys
import threading

from PySide6.QtCore import QObject, QTimer, Signal, Slot

from . import update


class Updates(QObject):
    finished = Signal(str, bool, str)

    def __init__(self, desk):
        super().__init__(desk)
        self.desk = desk
        self.busy = False
        self.finished.connect(self.report)
        self.timer = QTimer(self, interval=24 * 60 * 60 * 1000, timeout=self.daily)
        self.timer.start()
        QTimer.singleShot(15000, self, self.daily)

    def daily(self):
        if self.desk.s.get("auto_updates") and not os.environ.get("FFBENCH_CONFIG"):
            self.start(manual=False)

    def start(self, manual=True):
        if self.busy or self.desk.preview or "--base" in sys.argv:
            return
        self.busy = True
        if manual:
            self.desk.tray.showMessage("Xenode Ease", "Checking for updates…")

        def work():
            version, error = "", ""
            try:
                if release := update.check():
                    version = update.ready()
                    if version != release.version:
                        version = update.stage(release)
                else:
                    version = update.ready() or ""
            except update.UpdateError as problem:
                error = str(problem)
            except Exception as problem:
                # Keep URLs, response contents and machine-specific paths out of diagnostics.
                error = f"Could not prepare an update ({type(problem).__name__})."
            self.finished.emit(version, manual, error)

        threading.Thread(target=work, daemon=True, name="xenode-update").start()

    @Slot(str, bool, str)
    def report(self, version, manual, error):
        self.busy = False
        if self.desk.closing:
            return
        if version:
            message = f"Xenode Ease {version} is ready. Choose Install from the tray."
        else:
            message = error or "Xenode Ease is up to date."
        if manual:
            self.desk.note(message, "warn", aloud=False)
        elif version:
            self.desk.tray.showMessage("Xenode Ease update", message)
        elif error:
            self.desk.log(error)

    def install(self):
        desk = self.desk
        version = update.ready()
        if not version or self.busy or desk.closing or "--base" in sys.argv:
            return
        if desk.task or desk.plan.busy or desk.plan.todo or desk.asks() or desk.private.on or desk.pending_q or desk.busy_window():
            desk.note("Finish or stop the current task before installing the update.", "warn")
            return
        try:
            update.activate(version)
        except (OSError, update.UpdateError):
            desk.note("The update could not be activated. Try again from the tray.", "warn")
            return
        if "--watched" in sys.argv:
            desk.restart()
        else:
            desk.quit()  # the stable launcher loads it at the next start
