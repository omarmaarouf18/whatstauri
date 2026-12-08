%global appid io.github.omarmaarouf18.WhatsTauri
# Release builds are stripped by Cargo; there is nothing for a debuginfo package.
%global debug_package %{nil}

Name:           whatstauri
# Version and Release are filled in from Cargo.toml and git by .copr/Makefile.
Version:        0.1.0
Release:        1%{?dist}
Summary:        WhatsApp, light and native-feeling (WebKitGTK, no Chromium)
License:        MIT
URL:            https://github.com/omarmaarouf18/whatstauri
Source0:        %{name}-%{version}.tar.gz
# Every crate, vendored by .copr/Makefile, so the build runs offline.
Source1:        %{name}-%{version}-vendor.tar.gz

ExclusiveArch:  x86_64 aarch64

BuildRequires:  cargo
BuildRequires:  rust
BuildRequires:  gcc
BuildRequires:  pkgconfig(webkit2gtk-4.1)
BuildRequires:  desktop-file-utils
BuildRequires:  libappstream-glib

Requires:       webkit2gtk4.1
# Tray icon (loaded at runtime)
Requires:       libayatana-appindicator-gtk3
# Voice notes, video, calls
Requires:       gstreamer1-plugins-good
Requires:       gstreamer1-plugins-bad-free
Recommends:     gstreamer1-plugin-openh264
Recommends:     gstreamer1-plugin-libav
# Spell checking
Recommends:     hunspell-en
Recommends:     hunspell-ar

%description
The official WhatsApp Web in a WebKitGTK window, without Chromium. Chats, status,
channels and calls work as they do in the browser; the app adds system notifications,
a tray icon with unread count, file drag and drop, spell checking, and a layout that
fits any window size. Made for Hyprland and Noctalia. Not affiliated with WhatsApp or Meta.

%prep
%autosetup -n %{name}-%{version}
tar -xzf %{SOURCE1}
mkdir -p .cargo
cat > .cargo/config.toml <<'CFG'
[source.crates-io]
replace-with = "vendored-sources"

[source.vendored-sources]
directory = "vendor"
CFG

%build
cargo build --release --locked --offline

%check
cargo test --release --locked --offline
desktop-file-validate data/%{appid}.desktop
appstream-util validate-relax --nonet data/%{appid}.metainfo.xml

%install
install -Dm755 target/release/whatstauri %{buildroot}%{_bindir}/whatstauri
install -Dm644 data/%{appid}.desktop %{buildroot}%{_datadir}/applications/%{appid}.desktop
install -Dm644 data/%{appid}.metainfo.xml %{buildroot}%{_metainfodir}/%{appid}.metainfo.xml
install -Dm644 icons/%{appid}.svg %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/%{appid}.svg
install -Dm644 data/whatstauri.lua %{buildroot}%{_datadir}/%{name}/whatstauri.lua

%files
%license LICENSE
%doc README.md
%{_bindir}/whatstauri
%{_datadir}/applications/%{appid}.desktop
%{_metainfodir}/%{appid}.metainfo.xml
%{_datadir}/icons/hicolor/scalable/apps/%{appid}.svg
%{_datadir}/%{name}/

%changelog
* Tue Dec 08 2026 Omar Maarouf - 0.1.0-1
- First package.
