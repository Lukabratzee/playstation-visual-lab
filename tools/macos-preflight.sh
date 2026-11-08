#!/bin/sh
# Read-only macOS development-environment survey. No installations, network
# access, audio recording, credential inspection, or permissions changes.
set -eu

if [ "$(uname -s)" != "Darwin" ]; then
  echo 'This script is only intended for macOS.' >&2
  exit 1
fi

check_command() {
  label="$1"
  command_name="$2"
  echo "--- ${label} ---"
  if command -v "$command_name" >/dev/null 2>&1; then
    case "$command_name" in
      node|npm|cargo|rustc|cmake|git|python3|ffmpeg|swift)
        "$command_name" --version 2>&1 | head -n 2 || true ;;
      xcode-select)
        xcode-select -p 2>&1 || true ;;
      *) command -v "$command_name" ;;
    esac
  else
    echo 'Not found'
  fi
}

printf 'macOS version: '; sw_vers -productVersion
printf 'Kernel architecture: '; uname -m
printf 'Hardware model: '; sysctl -n hw.model 2>/dev/null || echo 'Unavailable'
# Do not output system serial numbers, user folders, MAC addresses or IDs.
check_command 'Xcode Command Line Tools' xcode-select
check_command 'Swift' swift
check_command 'Git' git
check_command 'Node.js' node
check_command 'npm' npm
check_command 'Cargo' cargo
check_command 'Rust compiler' rustc
check_command 'CMake' cmake
check_command 'Python' python3
check_command 'ffmpeg (optional)' ffmpeg
check_command 'Homebrew (optional)' brew
