#!/bin/bash

# OpenLight Setup Script for Raspberry Pi Zero 2W

# 1. Disable Desktop and enable Console Autologin
echo "Configuring console autologin..."
sudo raspi-config nonint do_boot_behaviour B2

# 2. Set GPU Memory
echo "Setting GPU memory to 128MB..."
if grep -q "gpu_mem" /boot/config.txt; then
    sudo sed -i 's/gpu_mem=.*/gpu_mem=128/' /boot/config.txt
else
    echo "gpu_mem=128" | sudo tee -a /boot/config.txt
fi

# 3. Add user to video and input groups
echo "Adding user $USER to video and input groups..."
sudo usermod -a -G video,input $USER

# 4. Disable screen blanking
echo "Disabling screen blanking..."
sudo sed -i 's/consoleblank=1/consoleblank=0/' /boot/cmdline.txt
if ! grep -q "consoleblank=0" /boot/cmdline.txt; then
    sudo sed -i 's/$/ consoleblank=0/' /boot/cmdline.txt
fi

# 5. Install dependencies
echo "Installing system dependencies..."
sudo apt-get update
sudo apt-get install -y libudev-dev libfontconfig1-dev libxkbcommon-dev libseat-dev libgbm-dev libinput-dev

# 6. Setup data directory
echo "Creating data directory..."
mkdir -p /home/pi/photos
mkdir -p /home/pi/calendars
touch /home/pi/kiosk_data.json
sudo chown pi:pi /home/pi/kiosk_data.json

echo "Setup complete. Please reboot for changes to take effect."
