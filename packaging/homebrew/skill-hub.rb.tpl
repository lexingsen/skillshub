# Template rendered by scripts/render-formula.sh after a release.
# Place it in a homebrew-tap repo as Formula/skill-hub.rb.
class SkillHub < Formula
  desc "Local skill marketplace and environment inspector for agent skills"
  homepage "https://github.com/lexingsen/skillshub"
  version "VERSION"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/lexingsen/skillshub/releases/download/v#{version}/skillhub-v#{version}-aarch64-apple-darwin.tar.gz"
      sha256 "ARM64_SHA256"
    end
    on_intel do
      url "https://github.com/lexingsen/skillshub/releases/download/v#{version}/skillhub-v#{version}-x86_64-apple-darwin.tar.gz"
      sha256 "X86_64_MAC_SHA256"
    end
  end

  on_linux do
    url "https://github.com/lexingsen/skillshub/releases/download/v#{version}/skillhub-v#{version}-x86_64-unknown-linux-gnu.tar.gz"
    sha256 "X86_64_LINUX_SHA256"
  end

  def install
    bin.install "skillhub"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/skillhub --version")
  end
end
