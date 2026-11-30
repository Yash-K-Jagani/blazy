class Blazy < Formula
  desc "Unified, AI-safe meta-package manager for 26 OS and language managers"
  homepage "https://github.com/Yash-K-Jagani/blazy"
  version "0.2.4"
  license "MIT"

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/Yash-K-Jagani/blazy/releases/download/v0.2.4/blazy-macos-aarch64.tar.gz"
      sha256 "2f503985bae740a79efb33c58fc8a90712c074e2cc11d5796ffea1654f5b8e45"
    else
      url "https://github.com/Yash-K-Jagani/blazy/releases/download/v0.2.4/blazy-macos-x86_64.tar.gz"
      sha256 "a3ea153278bb740a79ae0964aded271ad78f4efefb0e8e90e00c12e153f81a4"
    end
  end

  on_linux do
    url "https://github.com/Yash-K-Jagani/blazy/releases/download/v0.2.4/blazy-linux-x86_64.tar.gz"
    sha256 "424551f3568cfa1ea3070641687b24e3ad394eec371d715879d4bbdead0ad124"
  end

  def install
    bin.install "blazy"
  end

  test do
    assert_match "blazy", shell_output("#{bin}/blazy --version")
  end
end
