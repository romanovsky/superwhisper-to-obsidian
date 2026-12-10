class Sw2obsidian < Formula
  desc "Copy finished Superwhisper meeting notes into an Obsidian vault"
  homepage "https://github.com/romanovsky/superwhisper-to-obsidian"
  version "0.1"

  depends_on :macos

  on_macos do
    on_arm do
      url "https://github.com/romanovsky/superwhisper-to-obsidian/releases/download/v0.1/sw2obsidian-aarch64-apple-darwin.tar.gz"
      sha256 "05099e09670be68e31e6c85d53c0fd1bd0794ef51842d4c25bf15cfdbf113df3"
    end

    on_intel do
      url "https://github.com/romanovsky/superwhisper-to-obsidian/releases/download/v0.1/sw2obsidian-x86_64-apple-darwin.tar.gz"
      sha256 "9772e9dfa15cb47bb5353279040494594d4b56f983ba9b18abeb037de1b15eac"
    end
  end

  def install
    bin.install "sw2obsidian"
  end

  test do
    assert_match "Superwhisper", shell_output("#{bin}/sw2obsidian --help")
  end
end
