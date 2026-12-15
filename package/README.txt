VCRR (Velocity Core Render Runtime): runs the game's Xbox Series files on a Windows PC.
You need your own copy of the game's files; this package carries none of them.
Source, issues and documentation: https://github.com/sh4rron/vcrr

0. vcrr-launcher.exe  the easiest way: finds the game's folder, checks the PC, picks settings,
                   prepares the graphics once, then Play. The .cmd files below still work.
1. series-x.cmd    starts the game; it sees an Xbox Series X.
   series-s.cmd    the same, as an Xbox Series S: less video memory, the better pick for 8 GB cards.
                   The first launch asks for the game's folder (the one with
                   game_scarlett_master.exe) and the output size, and on an NVIDIA card sets the
                   driver's shader heap for bin\vcrr.exe (below), asking for administrator rights
                   once. Then it plays. Either keeps the intro video with -Intro: series-s.cmd -Intro
2. configure.cmd   only to change the folder or the output size later (Enter keeps each), or to
                   download DLSS, Streamline or FSR again if their files were deleted.

options.ini        the game's folder, the frame-rate cap, the output size and the game's budget
                   for streamed textures; read at each launch, the file explains each line.

In the game: F9 shows the performance panel (frame rate and time, memory); F10 the settings menu
(upscaler, frame generation, Reflex, controls, graphics), kept for the next launch.

Gamepads: Xbox pads, and DualShock 4 and DualSense pads over USB or Bluetooth. Mouse and keyboard
work out of the box; F10 > Controls has the bindings.

DLSS (upscaling, RTX cards), Streamline (DLSS frame generation, RTX 40 and 50 cards) and FSR
(upscaling and frame generation, any card) come in bin\dlss, bin\streamline and bin\fsr: NVIDIA's
and AMD's own unmodified files, as published on their GitHub repositories (THIRD-PARTY.txt).

NVIDIA's driver needs a larger shader heap for this program (setting 0x001ABC0F, 1024 MiB), or the
game's device is lost (exit -2005270523, 0x887A0005) after the loading screen. The driver keeps the
setting per program file name, so a profile made for another build's exe does not cover vcrr.exe.
The launch sets it (once, as administrator); by hand, from an administrator PowerShell in bin\:
    .\vcrr.exe nv-profile --mb 1024

What runs write stays here: cache\ (translated shaders and pipelines, made during the first runs,
so the first loads are slow), data\ (the game's saves and settings), logs\play.log. To report a
problem: bin\vcrr.exe zip-logs, and check the archive before sharing it.

To update: unpack the new package into a new folder and move data\ and cache\ over (saves,
settings and the shader cache); the first launch asks for the game's folder again.

Needs Windows 10/11 x64 and an NVIDIA RTX card with a current driver. AMD cards and Linux/Proton
are not tested with this build.

VCRR is free software under the GNU General Public License v3 (LICENSE.txt), a fork of LarpCity's
larp. The other libraries in bin\ are their makers' own files under their own licenses:
see THIRD-PARTY.txt.
