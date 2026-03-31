{ pkgs ? import <nixpkgs> {} }:

pkgs.mkShell rec {
  packages =  with pkgs; [
    imagemagick
  ];
}

