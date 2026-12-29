# Pushgun

[Français](README.fr.md)

Pushgun publishes and updates Garry's Mod content packs on the Steam Workshop. A content pack is a folder of models, materials, sounds or maps.

It compares your folder with the online version, shows what changed, and publishes when you click. Several people can work on the same pack: if someone published before you, Pushgun shows it and you choose what to keep.

It is free and its source code is open.

![The main window: the list of content packs, the changed files, and the two versions of a texture](docs/images/main-window.png)

- **See before you publish.** Added, modified and removed files, with a preview of textures and sounds.
- **Old files are kept.** A file that is replaced or removed from your folder is kept aside, for 30 days unless you change it.
- **Find duplicates.** Give the link of a collection, and Pushgun finds the files that are already in another pack.
- **Work on many packs.** Publish and download several packs in one go.
- **Coming from gmpublisher?** Pushgun finds the folders that you already use there.

| Publish several packs | Find duplicates |
|---|---|
| ![A window lists the packs to publish and to download](docs/images/publish-several.png) | ![A list of files that are already in another pack](docs/images/duplicates.png) |

## Install

You need Windows (64-bit), Steam, and a Steam account that owns Garry's Mod.

1. Open the [Releases page](https://github.com/Forcica/pushgun/releases). It is the only official place to download Pushgun.
2. Download the file that ends with `_x64-setup.exe`, and open it.
   `SHA256SUMS.txt` lets you check the file. The file that ends with `_portable.zip` runs without installing.

**Windows shows a blue warning?** "Windows protected your PC" appears because the program has no paid Windows certificate. If the file comes from the Releases page above, click "More info", then "Run anyway".

Pushgun looks for a new version on GitHub when it opens, then once a day, and offers it. Nothing is installed until you click. You can turn this off in "Settings".

**Update by hand:** download the new version and install it over the old one. Your settings stay.

**Uninstall:** use "Installed apps" in the Windows settings. Your content packs are never touched.

## First steps

1. Open Steam, then Pushgun.
2. Click "Choose a folder" and pick the folder that contains your content packs. Pushgun finds the ones that are already online.
3. Choose a pack. Read the list of changes, untick what you want to keep to yourself, write a short note, and click "Publish".

To publish a new pack, click **+**, then "Publish a new content pack".

To look around without any risk, press Windows + R and paste `%LOCALAPPDATA%\Pushgun\Pushgun.exe --demo`: invented packs, a fake Workshop, and nothing leaves your PC.

**Steam says that you are playing Garry's Mod?** This is normal while Pushgun talks to the Workshop, and for about a minute after. Wait for it to end before you start the game.

## Connect an assistant (MCP)

Another program on your PC can use Pushgun for you, if it speaks MCP. This is off until you turn it on.

1. In Pushgun: "Settings", then "Assistant (MCP)". Choose what it can do: "Look", "Ask" (every action waits for your click) or "Allow" (without your click, only in the packs you tick).
2. Click "Copy the configuration", and paste it into the MCP settings of your assistant.
3. Restart your assistant. A bar in Pushgun shows that it is connected, with a button to disconnect it.

Some actions always need your click, such as creating a pack or removing many files. The tools are listed in [docs/MCP.md](docs/MCP.md) (in French).

## What goes online

- On the Workshop: your files, your note, and a short history of versions, which holds the Steam name and SteamID of the person who published.
- On Discord: an announcement, only if you give a webhook address, or if the person who manages the content pack shares theirs with contributors. The line above the Publish button says so.
- With that sharing: an encrypted copy of the webhook address in the Workshop record of the pack, one per contributor. Only their Pushgun can open it. The record also holds their SteamID and a public key.
- Nothing else. There is no Pushgun account and no usage statistics.

To look for a new version, Pushgun reads one page on GitHub. GitHub sees your internet address, as for any page.

Pushgun never asks for your Steam password: it goes through Steam, already open on your PC. It cannot delete a Workshop page.

## Translate

Pushgun speaks English and French. All its texts are in [`langues/`](langues). [CONTRIBUTING.md](CONTRIBUTING.md) explains how to fix a sentence or add a language.

## Report a problem

[Open an issue](https://github.com/Forcica/pushgun/issues/new/choose). For a security problem, read [SECURITY.md](SECURITY.md) first.

## License

Copyright (C) 2026 Forcica. [GPL-3.0](LICENSE), with the additional terms of [NOTICE.md](NOTICE.md): keep the name of the author, say clearly that a modified version is modified, and give it another name and another icon.
The components that Pushgun uses keep their own licenses: [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt).

Pushgun is an independent tool. It is not made, endorsed or supported by Valve, Facepunch Studios or Physgun. Steam and Garry's Mod belong to their owners.
