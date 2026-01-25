{ pkgs ? import <nixpkgs> { } }:

pkgs.rustPlatform.buildRustPackage rec {
  pname = "nightfly-vb";
  version = "0.1.1";

  src = pkgs.lib.cleanSource ./.; # Refers to the local source code

  cargoLock.lockFile = ./Cargo.lock; # Path to your Cargo.lock file

  # A hash computed over all crate sources (dependencies).
  # You will need to calculate this hash the first time you build.
  # The build process will fail and provide the correct hash in the error message.
  cargoHash = "sha256-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA="; 

  meta = {
    description = "Vital Bracelet modifier CLI tool";
    homepage = "https://github.com/nightfly19/vb.git";
    license = pkgs.lib.licenses.mit;
    maintainers = [ ];
  };
}
