#!/bin/sh
# Records asciiverse/rattys-cube.cast, the catalog preview (100x30), with
# hub's castrec (a sibling checkout of hub, ../../hub). Run from the repo
# after cargo build --release.
#
# Turns by dragging stickers, a look around by dragging the background, a
# few keyboard turns, a scramble (seed 7) and its inspection, a few turns
# on the clock, Esc, a hint, then show me solving it.
set -eu
hub=${HUB:-../../hub}
home=$(mktemp -d)
s="w1"
s="$s;mpress,24,19;w0.05;mdrag,24,17;w0.05;mdrag,24,14;w0.05;mrelease,24,14;w0.6"
s="$s;mpress,40,20;w0.05;mdrag,44,19;w0.05;mdrag,48,18;w0.05;mrelease,48,18;w0.6"
s="$s;mpress,10,22;w0.05;mdrag,8,22;w0.05;mdrag,6,23;w0.05;mrelease,6,23;w0.5"
s="$s;kr;w0.3;ku;w0.3;kR;w0.3;kU;w0.8"
s="$s;kspace;w4"
s="$s;kf;w0.5;kr;w0.5;kU;w0.5;kl;w1.5;kesc;w0.6"
s="$s;kh;w1.8;kenter;w9.5;kq"
CAST_COLS=100 CAST_ROWS=30 HOME="$home" XDG_DATA_HOME="$home/data" \
  python3 "$hub/tools/castrec.py" asciiverse/rattys-cube.cast . "$s" -- target/release/rattys-cube --seed 7
rm -rf "$home"
