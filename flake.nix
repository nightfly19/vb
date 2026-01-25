# mostly ai-generated because I don't really know how to use nixos yet

{
  description = "nightfly-vb";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  };

  outputs = { self, nixpkgs }:
    let
      systems = [ "x86_64-linux" "aarch64-linux" "aarch64-darwin"];

      forAllSystems = nixpkgs.lib.genAttrs systems;
    in
    {
      packages = forAllSystems (system:
        let
          pkgs = import nixpkgs { inherit system; };
        in
        rec {
          nightfly-vb = pkgs.callPackage ./default.nix {};
          default = self.packages.${system}.nightfly-vb;
        });

      overlays.default = final: prev: {
        nightfly-vb = final.callPackage ./default.nix {};
      };

      apps = forAllSystems (system: {
        default = {
          type = "app";
          program = "${self.packages.${system}.default}/bin/vb";
          meta = {
            description = "nightfly-vb";
          };
        };
      });
    };
}
