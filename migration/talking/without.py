"""What Python once did by fixed rules when nobody looked at the screen: files by their age, downloads, songs in a list, a mail to oneself, articles.
Now somebody always looks, so each of these goes to the AI as it was said. That is why `documents`, `downloads`, `selfmail`, and parts of `media`
and `research` are not in Rust."""

from . import NOW, talk

FILES = (
    "Open the latest pdf",
    "Show the newest file",
    "Find and open the second most recent document",
    "Open the most recent one",
    "Open the latest invoice and prepare an email draft with the total",
    "Find the newest pdf invoice, read the amount and draft an email",
)
DOWNLOADS = ("Download https://example.com/report.pdf", "Download the file https://example.com/files/pictures.zip", "Save pending Edge download report.pdf")
SONGS = ("Find songs matching Silver Lines", "Search for songs on YouTube Music matching Silver Lines by Nora Lake", "Open YouTube Music and play Silver Lines")
MAIL = ("Send the Gmail draft to myself with subject Lunch", "Send Gmail draft to myself with subject 25 December")
TEXTS = (
    "Research about black holes on Wikipedia",
    "Read up on tea in Wikipedia and write the main points in Notepad",
    "Search the web for the opening hours of the library",
    "Look up the weather in Chennai",
    "Read this page and tell me the main points",
    "What does this page say?",
    "Summarize this article",
    "Write a short poem about rain in Notepad",
    "Make a note of what you have found",
)
SITES = ("Go to wikipedia.org", "Search YouTube for lofi", "Open YouTube and search for lofi", "Open Wikipedia")
PLAYER = ("Pause playback in Edge", "Resume media playback", "Pause audio playback", "Resume playback")


def talks():
    for kind, all_ in (("files", FILES), ("downloads", DOWNLOADS), ("songs", SONGS), ("a mail to oneself", MAIL), ("articles and texts", TEXTS), ("websites", SITES)):
        for one in all_:
            talk(f"without rules, {kind}: {one}", ("type", one), NOW)
    for one in PLAYER:
        talk(f"without rules, the player: {one}", ("type", one), NOW, ("wait", 1.0), playing=[dict(source="Edge", state="Playing" if "ause" in one else "Paused", title="Silver Lines", artist="")])
