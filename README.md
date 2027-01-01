# AK820 Pro for Linux

Make your AJAZZ AK820 Pro keyboard your own: paint its lights, change what its keys do, and put your own picture on its little screen. No Windows needed.

![The Lighting page, with a sunset painted across the keys](docs/lighting.png)

## What you can do

- **Light it up.** Choose from 19 effects, or paint every key in your own color.
- **See your music.** The keys dance to whatever your computer is playing.
- **Change any key.** Make Caps Lock an Escape key, or let one key do one thing when tapped and another when held.
- **Save yourself some typing.** One key can type a sentence, press a series of keys or open an app.
- **Decorate the screen.** Show a photo or an animated GIF.
- **Switch setups.** Keep one for games and one for late at night, and change between them with a click.

It is a small, fast app made for Linux. Your changes are stored in the keyboard, so they stay when you close the app.

## Will it work with my keyboard?

The AK820 Pro was made in several versions that look the same. This app is for one of them. To check yours, connect it with its cable, open a terminal and run:

```sh
lsusb | grep -i 0c45:880d
```

If you see a line of text, your keyboard is the right one. If nothing appears, the app will not work with it.

## Install

This works on Linux Mint 22, Ubuntu 24.04, Debian 13 and newer, on a 64-bit Intel or AMD computer.

1. Open the [download page](https://github.com/NickLitharis/ajazz-linux/releases/latest) and download the file that ends in `.deb`.
2. Open a terminal in the folder where you saved it, usually Downloads, and run:

   ```sh
   sudo apt install ./ak820_*.deb
   ```

3. Open **AK820 Pro** from your applications menu.

To remove the app, run `sudo apt remove ak820`.

<details>
<summary>I want to build the package myself</summary>

1. Install [Rust](https://rustup.rs), version 1.95 or newer.
2. Download the code of this project and open a terminal in its folder.
3. Run:

   ```sh
   packaging/build-deb
   sudo apt install ./target/ak820_*.deb
   ```

</details>

<details>
<summary>I use another kind of Linux</summary>

1. Install [Rust](https://rustup.rs), version 1.95 or newer. Then download the code of this project, open a terminal in its folder, and build and install the app:

   ```sh
   cargo build --release --workspace
   sudo install target/release/ak820 target/release/ak820-gui /usr/local/bin/
   ```

2. Let your user change the keyboard:

   ```sh
   sudo install -m 644 udev/70-ajazz-ak820pro.rules /etc/udev/rules.d/
   sudo udevadm control --reload
   ```

3. Unplug the keyboard and its receiver, and plug them in again.
4. Start the app with `ak820-gui`.

To show music on the keys, you also need `parec`. It is usually in a package called `pulseaudio-utils`.

</details>

## First steps

1. Connect the keyboard with its cable and open the app.
2. Go to **Settings** and click **Save backup**. With this file you can always go back to how your keyboard was.
3. Still in **Settings**, choose the picture that looks like your keyboard.

Now try things out. After you paint, change a key or delete a macro, you have half a minute to click **Undo** at the bottom of the window.

## Paint your keys

1. Open **Lighting** and click **Own colors**.
2. Pick a color.
3. Click keys, or drag across them.

**Color all keys** makes a good background to start from. To see your music instead, click **Show music**.

## Change what a key does

![The Keys page, showing what each key does together with Fn](docs/keys.png)

1. Open **Keys** and click a key in the picture.
2. Choose what it should do.
3. Click **Save key**.

Click **Together with Fn** to see and change what keys do while you hold Fn. The keys you have changed are violet, and **Back to factory action** brings the old one back.

> **Good to know:** holding Fn+Space resets the keyboard to how it left the factory. To prevent accidents, click **Together with Fn**, then Space, and save the action **Nothing**.

## Let one key do a whole series

![The Macros page, with a macro that types a sentence and presses Enter](docs/macros.png)

1. Open **Macros** and click **New macro**.
2. Add steps, such as typing text or pressing a key.
3. Give it a name and click **Save macro**.
4. Open **Keys**, click the key that should run it, and choose **Macro**.

Do not put passwords in a macro. Anyone who uses the keyboard can read them.

Opening apps works on the Cinnamon desktop of Linux Mint. The app adds a shortcut to your system settings for it, which you can find under Keyboard, Shortcuts, Custom Shortcuts. It stays there when you delete the macro.

## Put a picture on the screen

![The Screen page, with a sunset ready to send](docs/screen.png)

1. Open **Screen** and click **Choose a picture**, or drop one on the window.
2. See how it will look, and choose whether it fills the screen or is shown whole.
3. Click **Send to keyboard**. A long animation can take up to 3 minutes.

The new picture replaces the one on the keyboard, and that one cannot be saved first. Press Fn+Delete on the keyboard to switch between the picture and the clock.

## Switch between setups

![The Profiles page, with the profiles Games, Late night and Sunset](docs/profiles.png)

A profile remembers your keys, lighting, macros and settings. Set up the keyboard the way you like, open **Profiles**, and save it under a name. Later, click **Use** to go back to it, or choose it at the bottom left of the window.

## Cable or wireless?

| | Cable | Wireless receiver | Bluetooth |
| --- | --- | --- | --- |
| Lighting effects, keys, macros, settings | Yes | Yes | No |
| Own colors, Fn keys, clock | Yes | Not tested | No |
| Music on the keys, screen pictures | Yes | No | No |

This is about making changes, and the cable is the surest way. Once made, your changes stay in the keyboard however you connect it. Music is the exception: the app sends it live, so it needs the cable all the time.

## If something goes wrong

- **The app does not find the keyboard.** Connect the cable, and unplug and replug the keyboard once after installing. Then check that [your keyboard is the right version](#will-it-work-with-my-keyboard).
- **The music lights stay dark.** Play some sound on the computer. When you stop the music lights, your normal lights come back after a few seconds.
- **A macro types the wrong letters.** Set your computer to an English (US) keyboard layout.
- **I want everything back as it was.** Go to **Settings**, click **Restore a backup**, and choose the file you saved.

## For people who like the terminal

Everything in the window can also be done with the command `ak820`:

```sh
ak820 light waves --color ff5a00
ak820 key caps-lock esc
ak820 profile use Games
ak820 --help
```

Profiles and the names of your macros are kept in `~/.local/share/ak820`. If you are curious how the app talks to the keyboard, read [PROTOCOL.md](PROTOCOL.md).

---

This is an independent project. It is not made or supported by AJAZZ.

You are free to use, change and share it under the [MIT licence](LICENSE). The Lexend font inside the app has [its own licence](gui/fonts/OFL.txt).
