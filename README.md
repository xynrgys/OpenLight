# OpenLight Kiosk

OpenLight is a high-performance, Slint-based kiosk application designed specifically for the Raspberry Pi Zero 2W. It provides a unified family hub for calendar events, chore tracking, and a photo screensaver.

## Features

- **Multi-View UI:**
  - **Calendar View:** Merged events from Google Calendar and ICS files (local & remote).
  - **Chore List:** Per-user chore tracking with star rewards.
  - **Sidebar:** Toggleable navigation and global family member status.
- **Data Integration:**
  - **Google Calendar:** Seamless integration via OAuth2 Device Flow.
  - **ICS Support:** Supports both remote URLs and local `.ics` files.
  - **Offline Support:** Local persistence of chore progress and cached events in `/home/pi/kiosk_data.json`.
- **Hardware Optimized:**
  - **Direct Rendering:** Uses `slint-backend-linuxkms` for low-overhead rendering directly to the framebuffer.
  - **Memory Efficiency:** Pre-resizes images using the `image` crate to match screen resolution, preventing Out-of-Memory (OOM) crashes on the Pi Zero 2W.
- **Intelligent Screensaver:**
  - Automatically transitions to a photo screensaver after 5 minutes of inactivity.
  - Randomly rotates through images in `/home/pi/photos`.
  - Wakes up immediately on any touchscreen interaction.

## Prerequisites

- **Raspberry Pi Zero 2W** (or newer)
- **Touchscreen Display** (e.g., 800x480 resolution)
- **Rust Toolchain** (installed via [rustup.rs](https://rustup.rs))
- **System Libraries:** `libudev-dev`, `libfontconfig1-dev`, `libxkbcommon-dev`, `libseat-dev`, `libgbm-dev`, `libinput-dev`.

## Raspberry Pi Setup

To prepare your Raspberry Pi for OpenLight, run the provided setup script:

```bash
chmod +x setup.sh
./setup.sh
sudo reboot
```

The script configures:
- Console Autologin (disables Desktop).
- GPU Memory (128MB).
- User permissions for `video` and `input` groups.
- Screen blanking prevention.
- Necessary system dependencies.
- Data directories (`/home/pi/photos` and `/home/pi/calendars`).

## Compilation

You can compile the project directly on the Pi (may take a while) or cross-compile it for `aarch64-unknown-linux-gnu`.

```bash
cargo build --release
```

## Running the Application

To run OpenLight without a desktop environment, ensure you use the KMS backend:

```bash
export SLINT_BACKEND=linuxkms
./target/release/openlight
```

### Initial Configuration

On the first run, if Google Calendar is not yet linked:
1. The app will display an **Onboarding** screen.
2. Follow the instructions to visit the provided URL and enter the pairing code.
3. Once authenticated, the app will transition to the main view.

## Data Organization

- **Photos:** Place JPEG/PNG images in `/home/pi/photos/` for the screensaver.
- **Local Calendars:** Place `.ics` files in `/home/pi/calendars/` for manual calendar synchronization.
- **State File:** Application state (stars, chores) is saved at `/home/pi/kiosk_data.json`.

## Technical Notes

- **Inactivity Timer:** The app tracks all touch events globally. Any interaction resets the 5-minute inactivity timer.
- **Sync Interval:** The background sync loop polls external sources every 15 minutes.
- **Slint Version:** Built with Slint 1.9.
