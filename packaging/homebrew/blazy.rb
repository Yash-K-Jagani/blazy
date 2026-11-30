class Blazy < Formula
  desc "Unified, AI-safe meta-package manager for 26 OS and language managers"
  homepage "https://github.com/Yash-K-Jagani/blazy"
  version "0.2.4"
  license "MIT"

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/Yash-K-Jagani/blazy/releases/download/v0.2.4/blazy-macos-aarch64.tar.gz"
      sha256 "REPLACE_WITH_SHA256_ON_RELEASE"
    else
      url "https://github.com/Yash-K-Jagani/blazy/releases/download/v0.2.4/blazy-macos-x86_64.tar.gz"
      sha256 "REPLACE_WITH_SHA256_ON_RELEASE"
    end
  end

  on_linux do
    url "https://github.com/Yash-K-Jagani/blazy/releases/download/v0.2.4/blazy-linux-x86_64.tar.gz"
    sha256 "REPLACE_WITH_SHA256_ON_RELEASE"
  end

  def install
    bin.install "blazy"
  end

  test do
    assert_match "blazy", shell_output("#{bin}/blazy --version")
  end
end
