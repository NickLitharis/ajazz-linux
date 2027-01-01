# ak820

Changes the keys, lighting, macros, settings and screen of an AJAZZ AK820 Pro on Linux.

It supports the revision with USB ID `0c45:880d`. Check yours with `lsusb`.

## Install

1. Build the tool. This needs Rust 1.89 or newer.

   ```sh
   cargo build --release
   sudo install target/release/ak820 /usr/local/bin/
   ```

2. Allow your user to change the keyboard:

   ```sh
   sudo install -m 644 udev/70-ajazz-ak820pro.rules /etc/udev/rules.d/
   sudo udevadm control --reload
   ```

3. Unplug the keyboard and its receiver, and plug them in again.

The `music` command also needs `parec`, from the package `pulseaudio-utils`.

## Use

Save a backup first. `restore` puts it back.

```sh
ak820 backup my-keyboard.txt
ak820 --help
```

A backup does not include the screen picture.

Holding Fn+Space resets the keyboard to its factory settings. To turn that off, run `ak820 key fn+space none`.
