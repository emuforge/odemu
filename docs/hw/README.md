# The hardware

Each page describes one part of the Magnavox Odyssey 2 and Philips Videopac G7000, how odemu
emulates it, where its facts come from, and what is missing or a guess.

- [CPU, memory, and ports](memory.md): the Intel 8048, Port 1 decoding, 128 B external RAM, and copy mode
- [The video chip (8244/8245)](vdc.md): geometry, timing, registers, write blocking, collisions, luminance, and palette
- [Sound](sound.md): the 8244/8245 24-bit shift register, noise, bit-banged audio, and sub-scanline sampling
- [Cartridges](cartridges.md): 2 KB / 4 KB / 8 KB banking, Philips Videopac 4 KB XROM, and region detection
- [Keyboard and joysticks](input.md): the 6×8 membrane keyboard matrix, 74LS148 encoder, and dual joysticks
- [The BIOS](bios.md): odemu's built-in 8048 ROM replacement and how each routine was verified
