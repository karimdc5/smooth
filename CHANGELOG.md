# Changes

What is under a version here becomes the text of its release, and what the program shows before it updates. So it is written for
those who use Smooth: what they will notice, in plain words.

## 2026.12.4

### Better

- One page for everything on the bar. Add apps shows both groups at the top, App icons and Tray icons, as they are on the bar. Pick one, then click the
  apps you want in it, or the small × to take one off. An app can be in both.
- Pin icons in quick settings opens that page at the tray icons, with what runs in the background first, instead of a long list of switches.
- The glass icons look the same whether their app is open or not: always its logo, with a small light for a message or a call. A dot below shows
  that it has a window. An icon that draws a number, such as a temperature, keeps it. The wallpaper no longer makes some of them darker than others.

### Fixed

- Login codes from notifications are no longer written to the disk. They are forgotten when Smooth closes, unless you pin one, and those that
  older versions wrote down are removed when this one starts.

## 2026.12.2

### If you have 2026.12.1 or older

- Your copy does not tell you about this version, because it could not notice changes you made to its code, for example for your headset, and would
  replace them. Ask your Claude to read "When the code was changed" in SETUP.md. It brings this version in and keeps your changes. From then on
  Smooth tells you by itself.

### New

- From this version on, Smooth notices by itself that its code was changed. It never replaces such a copy, and has a message for your Claude instead.
- Add apps: right-click the bar to see every app on this PC, the well-known ones first. One click puts it on the bar, another takes it off. What is
  missing you drop there or choose yourself: a program, a folder or a website, with a name of your own.
- Every app next to the tray icons can now stay there for good, also when it is closed or force quit. A click opens it again. "Pin icons" in
  quick settings has a switch for each, and Add apps can put any app there. Or right-click an app on the bar.
- Rogue works in the window or tab you mean. Say "in the bakery tab", choose it from a list, or drag the target from his chat onto it. A frame shows
  where he is.
- Search in Start finds files on every drive, by name, kind or day, even with a typing mistake. The list of names stays on this computer.
- Skip this version is next to Later and Update now. You hear nothing more until there is a newer one, and Settings → About still has it.

### Better

- Rogue checks whom a message goes to, and asks when a name fits more than one person or nobody. He sends it once.
- When Rogue stops, he says why: Esc, the mouse, or another program that moved the pointer.
- The list of tray icons shows the real logo of each app. A small light on it says that something is going on there, such as a call.

### Fixed

- Rogue no longer takes it for your hand when the pointer jumps at the edge between two screens, or when the mouse trembles a little.
- The last row in the list of what is on the bar was covered when you scrolled down.
- If a setting has one entry this version does not know, only that entry is left out, and not the whole order of your bar.

## 2026.12.1

The first version of this Smooth, with Rogue, that comes to you by itself.

### New

- A tutorial shows everything Smooth can do, on ten short pages. It opens once after this update. You can skip it, and open it again under
  Settings → General.
- New versions like this one tell you on the bar when they are here. Nothing is installed until you click Update now.

### Better

- The logo is set in tinted glass, and takes the colour of your accent.

### Fixed

- The old version also comes back when the file of a new one was taken away while it started.

## 0.5.0

### New

- Icons of programs in the background can be pinned to the bar. Choose "Pin icons" in quick settings, or go to Settings → Bar → Tray
  icons.
- With a bar on every screen, each can show only the apps that have a window there. It is "Open apps" under Settings → Bar.
- Panels can float beside the bar, so nothing on it moves when they open. Turn on "Floating panels" under Settings → Bar.
- The preview of a player has buttons for previous, pause and next, and they reach that player and no other.
- The volume of each app is one click away: the arrow next to the volume in quick settings.
- The size of the app icons on the bar can be chosen, from 16 to 32 pixels.
- A middle click can close an app instead of opening a new window. There is a switch for it under Settings → Bar.
- The disk island can show how busy the disk is instead of the free space.
- The accent can be the one of Windows. That also follows programs with moving wallpapers when they set it.
- The brightness of a screen that shows HDR can be changed.

### Better

- Search finds files on all disks when Windows is set to index them.
- New programs show up in Start within seconds, and uninstalled ones leave it.
- A click on a notification opens what it is about when the program says where that is.
- The bar steps aside for more games, not only those from Steam.
- Another tab or another page of the settings changes only what is new, and the rest no longer blinks. Changing a colour or a size no
  longer takes you back to the top of the page.
- Icons in the notification area are sharp.
- A picture of the wallpaper stands in for the glass on Windows 10, and the icons there are no longer empty boxes. Smooth is still made
  for Windows 11.

### Fixed

- SourceTree and other programs that show their progress on the taskbar no longer crash at their start.
- Menus of icons in the background stay open, and the bar no longer covers their last entries.
- Pinned profiles of Chrome and Brave have their own icon, open, and keep their windows to themselves.
- The bar comes back over maximized windows that draw their own title bar.
- Programs that dim the screen or draw on it no longer make the bar go away.
- Alt+Tab goes to the previous window even when the pointer lies over another one.
- Turning off the bar on other screens no longer crashes Smooth when the settings are open on one of them.
- A laptop beside a bigger screen has its brightness back, and a screen that cannot be dimmed no longer dims another one.
- Events made in other time zones show at the right time. Events on weekdays stay away from the weekend, and those that give their length
  have one.
- "timer 1.5h" runs for an hour and a half, not for fifteen hours.
- A screenshot flies into the pill once, not twice.
- The preview of a colour stays in sight while you pick it.

Most of this was made by people who joined in since the last version. Thank you @yanexx01, @W4L0KI, @marotherwise, @ardakrt, @till-tus,
@AetherLapse, @usopp-sama, @VitorAf0nso, @desmonub, @juminai, @MihCWats, @samu-el, @Kukzze, @yrCodem, @uqruu8, @arex6240,
@Jnyananjan, @dlndaii, @n3vzery, @electr0x0 and everyone who wrote down what went wrong!

## 0.4.1

### Fixed

- Maximized windows end where the bar begins. The space for the bar was not kept before, so it covered their edge.
- Pinned programs like Steam and Proton VPN have their icon back, and open with a click.
- Icons of programs in the background stay in the list. Some of them, Proton VPN for one, were gone after a moment.
- Windows of programs that run as administrator come back when you click them on the bar.
- Pins keep the order they have on the Windows taskbar, also when some of the programs are open already.
- Smooth no longer closes right after its start on some versions of Windows when there are a few notifications.
- The bar no longer waits for the Windows taskbar to answer. That could make it hang, most of all on older versions of Windows 11.
- Events that repeat every month show all their dates, and "the second Tuesday" or "the last working day" are understood.

### Better

- Win+B goes to the icons of programs in the background. The arrow keys move between them, and Shift+F10 or the menu key opens their
  menu.

Most of this comes from people who found the cause or sent the fix. Thank you @sakazux, @sh-ayu, @pyrosensei, @pabloescobar-reborn,
@sivasaiboggu and @MortezaFp!

## 0.4.0

### New

- Win+V opens what you copied: texts, links, colours, files, and pictures large enough to see. Type to search, and Enter puts it
  right where you were typing. What you need often can be kept for good.
- A screenshot flies into the pill and waits there for a few seconds. Drag it into a chat or a folder, or point at it for a closer
  look and draw on it. It goes away by itself and stays in the list. If you would rather not see it, there is a switch under
  *Settings → Notifications*.
- Everything in the list can be dragged out into any program.

### Better

- The bar no longer comes out over a game or a video in full screen when the pointer gets to the edge of the screen.

## 0.3.1

### Better

- A program started from Start, from search or from the bar has the keyboard at once. Before, you often had to click into it first,
  most of all with browsers.

## 0.3.0

### New

- The menu of an app in Start and in search opens the location of its file, and uninstalls it after a question. Apps from the Store
  also have a way to their settings there.
- The menu of an app on the bar opens the location of its file too.

### Better

- Menus over a panel are frosted, so that the text under them no longer shines through.

## 0.2.0

The first version to download, and the first that can replace itself with the next one.

### New

- Smooth looks for new versions. The pill says when there is one, a click shows what is new, and one more click brings it. If the
  new version does not start, the old one takes its place again.
- Windows can be moved by dragging their preview out of the bar, also to another screen.
- The agents of T3 Code can speak up in the pill when they need an answer. It is off until you switch it on under Notifications.
- Apps found by searching can be pinned to Start.

### Better

- Alt+Tab lays windows out wider than tall, so two or three of them are next to each other.
- A bar that hides comes back faster, and spreads out from where the pointer is.
- AI limits take less room: small rings on the bar, everything else after a click.
