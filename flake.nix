# A development shell with everything the factory's suite needs.
#
#   nix develop                 # enter the shell
#   nix develop -c make test    # run the Gherkin suite
#   nix develop -c bin/factory --seed tetris/spec.md --target tetris/tetris-001
#
# `cargo` comes from rustup (stable) inside the shell, so the factory
# builds the same way everywhere. With direnv, `direnv allow` gets you
# the same shell automatically.
{
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-25.11";

  outputs = { self, nixpkgs }:
    let
      systems = [ "x86_64-linux" "aarch64-linux" "x86_64-darwin" "aarch64-darwin" ];
      forAll = f:
        builtins.listToAttrs (map (system: {
          name = system;
          value = f (import nixpkgs {
            inherit system;
          });
        }) systems);
    in
    {
      devShells = forAll (pkgs: {
        default = pkgs.mkShell {
          packages = with pkgs; [
            rustup
            nodejs
            git
            bash
          ];
          shellHook = ''
            # Silence rustup's toolchain prompts on first use.
            export RUSTUP_TOOLCHAIN=stable
          '';
        };
      });
    };
}
