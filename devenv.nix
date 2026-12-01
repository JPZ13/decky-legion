{ pkgs, ... }:

{
  # musl gives a static binary. Decky runs plugins with its own
  # LD_LIBRARY_PATH, which breaks dynamically linked tools.
  languages.rust = {
    enable = true;
    channel = "stable";
    targets = [ "x86_64-unknown-linux-musl" ];
  };

  languages.javascript = {
    enable = true;
    pnpm.enable = true;
  };

  packages = [ pkgs.zip ];
}
