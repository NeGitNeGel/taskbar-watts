# Taskbar Watts

Shows how many watts your Windows PC is using, right on the taskbar.

![30 W, CPU+GPU, next to the network, sound and battery icons](docs/preview.png)

One 270 KB program written in Rust with no other libraries. It never connects to the internet. [Türkçe](README.tr.md)

## What the number means

| Colour | When | What is counted |
| --- | --- | --- |
| Green, `total` | On battery | Everything. This is the power leaving the battery |
| Orange, `CPU+GPU` | Plugged in | The processor and the NVIDIA card only, **not the whole computer** |
| Grey, `no sensor` | | Nothing could be read |

Windows doesn't tell programs how much a plugged-in computer draws in total. For that you need a meter at the wall socket.

The number is new every 2 seconds. It hides while an app is full screen. Right-click it to exit.

## Install

1. Download the zip from the [latest release](https://github.com/NeGitNeGel/taskbar-watts/releases/latest) and unpack it.
2. Double-click `INSTALL.cmd` and allow the administrator prompt.

It copies the program to `C:\Program Files\Taskbar Watts` and starts it with every sign-in. The program isn't code-signed, so Windows may warn you the first time.

To remove it, run `UNINSTALL.cmd` in that folder.

## What you need

- 64-bit Windows 11. The preview was taken there, and I haven't tried Windows 10.
- For the processor: an Intel chip or an AMD Ryzen, and the free [PawnIO](https://pawnio.eu) driver. The installer asks before it installs it. AMD reading is new and hasn't been tried on an AMD computer yet.
- For the graphics card: NVIDIA with its normal driver. Only the first card is read.

It runs as administrator because the processor's energy counter can't be read without it. The program only uses its module to read the energy counter.

## Good to know

- On one Intel laptop the processor value stayed within 0.6 W of LibreHardwareMonitor in five readings, and the graphics card value was the same.
- The green battery value comes straight from Windows, but I haven't checked it against a meter.
- It uses about 28 MB of memory, probably mostly NVIDIA's own library.
- It is drawn for a dark taskbar at the bottom of the main screen. On a light taskbar you get a dark box.

If it is wrong or missing on your computer, [open an issue](https://github.com/NeGitNeGel/taskbar-watts/issues) with your processor, graphics card and Windows version.

## Build it yourself

With [Rust](https://rustup.rs) and the Visual Studio C++ build tools:

```
cargo build --release
```

`taskbar-watts.exe --log out.txt` writes five readings to a file instead of showing the number.

## Licence

[MIT](LICENSE). The bundled `IntelMSR.bin` and `AMDFamily17.bin` belong to [PawnIO.Modules](https://github.com/namazso/PawnIO.Modules) and is under LGPL-2.1, see [THIRD-PARTY.txt](THIRD-PARTY.txt).
