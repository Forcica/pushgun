# Security

## Report a vulnerability

Please do not open a public issue. Use [the private form](https://github.com/Forcica/pushgun/security/advisories/new) of this repository. Say which version you use, what an attacker could do, and how to reproduce it. You can write in English or in French.

Only the latest version is corrected.

## What matters most

- Something is published, downloaded or deleted without the click, or outside the rights, that the user gave.
- A damaged or malicious file (GMA, texture, model, sound, image) that writes outside its folder or runs code.
- A program that uses the MCP channel to go around the rights set in "Assistant (MCP)".
- A leak of the Discord webhook address. Pushgun keeps it in the Windows Credential Manager, and never in its files or in its technical report. When you share it with contributors, the Workshop record holds one encrypted copy for each of them (X25519 sealed box). A contributor can read the address on their own PC: change it when you remove someone.
- An update that is installed without the signature of the author.

A program that already runs with your Windows account can do what you can do. That alone is not a vulnerability of Pushgun.

## Official downloads

The [Releases page](https://github.com/Forcica/pushgun/releases) of this repository is the only official source.
