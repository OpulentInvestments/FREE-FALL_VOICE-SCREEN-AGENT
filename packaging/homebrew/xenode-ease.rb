# Homebrew cask template, filled at release: the Release workflow sets `version`
# and `sha256` (the SHA-256 of XenodeEase-macOS.dmg as listed in SHA256SUMS) and
# attaches the filled xenode-ease.rb to the release. The zero placeholder below
# never matches a real download, so an unfilled cask fails closed.
cask "xenode-ease" do
  version "0.0.0"
  sha256 "0000000000000000000000000000000000000000000000000000000000000000"

  url "https://github.com/santhoshkumar-dev/freefall-windows/releases/download/v#{version}/XenodeEase-macOS.dmg",
      verified: "github.com/santhoshkumar-dev/freefall-windows/"
  name "XenodeEase"
  desc "Open-source voice and screen agent that clicks and types in your apps"
  homepage "https://santhoshkumar-dev.github.io/freefall-windows/"

  livecheck do
    url :url
    strategy :github_latest
  end

  depends_on arch: :arm64
  depends_on macos: ">= :sonoma"

  app "XenodeEase.app"

  zap trash: [
    "~/.config/xenode-ease",
    "~/.xenode-ease",
    "~/Library/Application Support/XenodeEase",
    "~/Library/Logs/XenodeEase",
    "~/Library/Preferences/ai.xenode-ease.app.plist",
  ]

  caveats <<~EOS
    XenodeEase is not notarized yet. The first time you open it, macOS blocks it:
    open System Settings > Privacy & Security and click Open Anyway.
  EOS
end
