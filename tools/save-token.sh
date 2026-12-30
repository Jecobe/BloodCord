#!/bin/sh
# Saves a user-account token where only you can read it, without showing it or
# putting it in your shell history. Run it in your own terminal.
umask 077
dir="$HOME/.config/bloodcord"
mkdir -p "$dir"
printf 'Paste the token and press Enter (it stays hidden): '
trap 'stty echo' EXIT INT TERM
stty -echo
IFS= read -r token
stty echo
echo
token=$(printf %s "$token" | tr -d '"[:space:]')
[ -n "$token" ] || { echo "Nothing saved."; exit 1; }
printf '%s\n' "$token" > "$dir/user-token"
chmod 600 "$dir/user-token"
echo "Saved. Start BloodCord with: ./bloodcord-guard --user"
