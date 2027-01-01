# ak820

Changes the keys, lighting, macros, settings and screen of an AJAZZ AK820 Pro on Linux.

It supports the revision with USB ID `0c45:880d`. Check yours with `lsusb`.

## Install

1. Build the window app and the command-line tool. This needs Rust 1.95 or newer.

   ```sh
   cargo build --release --workspace
   sudo install target/release/ak820 target/release/ak820-gui /usr/local/bin/
   ```

2. Allow your user to change the keyboard:

   ```sh
   sudo install -m 644 udev/70-ajazz-ak820pro.rules /etc/udev/rules.d/
   sudo udevadm control --reload
   ```

3. Unplug the keyboard and its receiver, and plug them in again.

Showing music on the keys also needs `parec`, from the package `pulseaudio-utils`.

## Use

Run `ak820-gui` to open the window. Before you change anything, choose Save backup in Settings.

The command-line tool does the same things:

```sh
ak820 backup my-keyboard.txt
ak820 --help
```

A backup does not include the screen picture.

Holding Fn+Space resets the keyboard to its factory settings. To turn that off, open Keys, choose Together with Fn, click Space, and save the action Nothing. Or run `ak820 key fn+space none`.
