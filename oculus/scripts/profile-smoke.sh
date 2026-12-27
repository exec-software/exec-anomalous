#!/usr/bin/env bash
# Exercise independent VM processes in a private, disposable Linux profile.
set -euo pipefail
umask 077
vm=$1
program=$2
work=$(mktemp -d "${TMPDIR:-/tmp}/oculus-profile.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
directory="$work/test profile"
settings="$directory/settings.bin"
lock="$directory/settings.lock"
active="$directory/layout-1"
spare="$directory/layout-0"
run() {
    "$vm" --no-ai --strict-bounds --memory-mode=safe "$program" -- "$1" "$directory" "${@:2}"
}
stamp() {
    stat -c '%n %i %s %a %y %z' "$directory" "$directory"/*
}
read_only() {
    stamp >"$work/before"
    run "$@"
    stamp >"$work/after"
    cmp "$work/before" "$work/after"
}

directory='' run ephemeral
(
    directory="$work/storage profile"
    run storage
    run schedule
    run reopen-schedule
    read_only disabled
)
(
    # Each step reopens the same private profile in a fresh VM.
    directory="$work/wiring profile"
    run connect
    run forget
    read_only forgotten
)
mkdir "$directory"
run reject
[[ -z $(ls -A "$directory") ]]
rmdir "$directory"
run create
[[ $(stat -c %a "$directory") == 700 && ! -e "$spare" ]]
for file in "$active" "$settings" "$lock"; do
    [[ $(stat -c %a "$file") == 600 ]]
done
read_only drag
run edit
[[ $(stat -c %a "$spare") == 600 ]]
read_only verify
(flock -xn 9 && read_only reject) 9<>"$lock"
cp -a "$directory" "$work/good"

# A different, well-formed layout is also wrong for the committed version.
cp "$spare" "$active"
read_only reject
printf X >"$active"
read_only reject
truncate -s 4097 "$active"
read_only reject
rm "$active"
read_only reject
ln -s "$work/good/layout-1" "$active"
read_only reject
rm "$active"
cp "$work/good/layout-1" "$active"
chmod 644 "$active"
read_only reject
chmod 600 "$active"
chmod 755 "$directory"
read_only reject
chmod 700 "$directory"
mv "$lock" "$work/lock"
read_only reject
mv "$work/lock" "$lock"
mv "$settings" "$work/settings"
read_only reject
mv "$work/settings" "$settings"

# Neither replacement can be hidden by an otherwise healthy save.
for file in settings.bin layout-1; do
    run damaged "$file"
    [[ $(cat "$directory/$file") == '*' ]]
    cmp "$spare" "$work/good/layout-0"
    read_only reject
    cp "$work/good/$file" "$directory/$file"
done

# A torn or missing spare is harmless. An unsafe one blocks publication.
rm "$spare"
ln -s "$work/good/layout-0" "$spare"
read_only verify
read_only refuse
rm "$spare"
ln "$work/good/layout-0" "$spare"
read_only refuse
rm "$spare"
read_only verify
printf X >"$spare"
read_only verify
run resave
cmp "$active" "$work/good/layout-1"
read_only rotated
echo 'oculus profile smoke passed'
