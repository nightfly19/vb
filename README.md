Mostly a reimplentation of https://github.com/cfogrady/VB-DIM-Reader + simple command line tool for dumping DIMs to a directory and rebuilding the images

# DIM Memory Layout
0x00_0000             Header
0x03_0000 - 0x04_0000 stats
0x04_0000 - 0x05_0000 evolution requirements
0x05_0000 - 0x06_0000 adventures
0x06_0000 - 0x07_0000 sprite dimensions
0x07_0000 - 0x08_0000 fusions
0x08_0000 - 0x10_0000 specific fusions
0x10_0000            sprite data
0x3F_FFFE - 0x40_0000 checksum

# Sprites

## System sprites

0 icon
1 background
2-8 egg hatching

## Character sprites

### Level 0

0 Name
1-2 idle
3
4
5 sleep?

### Level 1

0 name
1-2 idle
3
4
5 sleep?
6 evolved!

### Level 2-5

0 name
1-2 idle
3-4 walk
5-6 run
7-8 training?
9 happy/victory
10 sleep?
11 attack?
12 run frame 2 aganin?
13 evolved!
