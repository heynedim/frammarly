# The Homebrew cask for Frammarly. This is the template: homebrew.yml fills in
# the version and checksum when a release is published and pushes the result
# to github.com/heynedim/homebrew-tap, where `brew` reads it from.
#
#   brew install --cask heynedim/tap/frammarly
cask "frammarly" do
  version "@VERSION@"
  sha256 "@SHA256@"

  url "https://github.com/heynedim/Frammarly/releases/download/v#{version}/Frammarly_darwin_aarch64.dmg"
  name "Frammarly"
  desc "Fixes the grammar of selected text with a local model"
  homepage "https://github.com/heynedim/Frammarly"

  livecheck do
    url :url
    strategy :github_latest
  end

  # Add `auto_updates true` once the release carries signed update files
  # (TAURI_SIGNING_PRIVATE_KEY is set): from then on the app updates itself
  # and `brew upgrade` should leave it alone.

  depends_on arch: :arm64
  depends_on :macos

  app "Frammarly.app"

  # The app is not notarized. Without this macOS refuses to open it the first
  # time and the user has to go through Privacy & Security.
  postflight_steps do
    run "/usr/bin/xattr", args: ["-dr", "com.apple.quarantine", "{{appdir}}/Frammarly.app"]
  end

  uninstall launchctl: "Frammarly",
            quit:      "com.nedim.frammarly"

  zap trash: [
    "~/Library/Application Support/com.nedim.frammarly",
    "~/Library/Caches/com.nedim.frammarly",
    "~/Library/LaunchAgents/Frammarly.plist",
    "~/Library/Preferences/com.nedim.frammarly.plist",
    "~/Library/Saved Application State/com.nedim.frammarly.savedState",
    "~/Library/WebKit/com.nedim.frammarly",
  ]
end
