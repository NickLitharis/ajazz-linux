# ak820

Changes the keys, lighting, macros, settings and screen of an AJAZZ AK820 Pro on Linux.

It supports the revision with USB ID `0c45:880d`. Check yours with `lsusb`.

## Install

Building needs Rust 1.95 or newer.

### Debian, Ubuntu and Mint

```sh
packaging/build-deb
sudo apt install ./target/ak820_*.deb
```

This adds AK820 Pro to the applications menu. To remove it, run `sudo apt remove ak820`.

### Other systems

1. Build and install the window app and the command-line tool:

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

Open AK820 Pro from the applications menu, or run `ak820-gui`. Before you change anything, choose Save backup in Settings.

If your keyboard is not the white and purple one, choose yours in Settings, so that the window shows the right colors.

The command-line tool does the same things:

```sh
ak820 backup my-keyboard.txt
ak820 --help
```

A profile holds your keys, lighting, macros and settings, so that you can switch between setups. Save and use them in Profiles, switch and save at the bottom left of the window, or run `ak820 profile save Games` and `ak820 profile use Games`. They are kept on this computer, in `~/.local/share/ak820/profiles`.

You can give macros names. The keyboard has no room for them, so they are kept on this computer, in `~/.local/share/ak820/macro-names.txt`.

On the Cinnamon desktop of Linux Mint, a macro can also open apps. The window adds a shortcut for each app to the system settings, under Keyboard, Shortcuts, Custom Shortcuts. These shortcuts belong to this computer, so on another one the macro does nothing until you choose the app again. They stay when you delete a macro, and you can remove them there.

Backups and profiles do not include the screen picture.

Holding Fn+Space resets the keyboard to its factory settings. To turn that off, open Keys, choose Together with Fn, click Space, and save the action Nothing. Or run `ak820 key fn+space none`.
