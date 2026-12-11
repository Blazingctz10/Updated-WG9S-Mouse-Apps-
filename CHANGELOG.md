# Changelog

Semua perubahan penting pada **FK9S Fantech** (controller desktop untuk **Fantech Kanata S Wireless / WG9S**) dicatat di file ini.

---

## [Unreleased] (Post-`v0.1.2` on `main`)

### Fixed
- **NSIS Installer Upgrade & Uninstall**:
  - Menutup paksa proses `wg9s-desktop.exe` dan `FK9S-Fantech.exe` yang masih berjalan di system tray sebelum uninstall/upgrade (`d6c5148`, `90b275e`).
  - Menambahkan migrasi registry di `nsis-hooks.nsh` (`HKCU\Software\fk9s\FK9S Fantech` -> `HKCU\Software\Gemini&ZLRFT\FK9S Fantech`) agar proses **Uninstall before installing** dari versi `0.1.0` berjalan normal tanpa path `_?=` kosong (`90b275e`).

---

## [0.1.2] - 2026-12-11

### Added
- **Auto-Updater (`tauri-plugin-updater`)**: Menambahkan pengecekan dan instalasi pembaruan otomatis langsung dari aplikasi melalui endpoint GitHub Releases `latest.json` (`3a4c0c2`).
- **Overhaul UI & Multi-Theme**: Tata letak desktop baru dengan navigasi tab serta dukungan tema **Kuro Dark**, **Clean Light**, dan **System** (`bddc2ce`).

---

## [0.1.1] - 2026-12-02

### Changed
- Menetapkan author rilis ke **Gemini&ZLRFT** dan memperbaiki penyiapan asset GitHub Release (`*-setup.exe`, `*-installer.zip`, `*-portable.zip`) di workflow CI (`20d6bc4`).

---

## [0.1.0] - 2026-12-02

### Added
- **Controller Inti WG9S**: Kontrol perangkat keras Fantech WG9S via HID (DPI, polling rate, pembacaan baterai), remap tombol samping (`WH_MOUSE_LL`), serta reset flash binding Mouse4/Mouse5 agar remap software mengambil alih (`ce86fc3`, `332d5bc`).
- **Sistem Profil Terpadu**:
  - Instant-apply & auto-save per preset (`00eecd5`), persistensi profil aktif dan ringkasan live per profil (`0078731`).
  - Penyatuan pengaturan Middle Click, `remap_enabled`, dan `auto_switch_enabled` ke dalam profil (`d60d7d0`).
  - Tombol **Save & Apply**, **Rename**, **Discard**, serta konfirmasi **Delete** profil (`5fd460c`).
- **Desain & Branding FK9S Fantech**:
  - Implementasi desain **FK9S Kuro** dengan left rail dan stage mouse interaktif (`a2eccac`), rebranding menjadi **FK9S Fantech** (`16022ff`), ikon aplikasi/tray multi-ukuran (`bcdaed4`), dan ukuran jendela awal yang ringkas `920x580` (`067c793`).
- **System Tray & Quick Switch**:
  - Ikon tray tertanam dengan klik-kiri untuk ganti profil cepat (`4e31047`) serta popup tray kustom bertema Kuro tanpa border putih DWM (`3ea22b0`, `0c342d4`).
- **Packaging & CI/CD**:
  - Konfigurasi bundle NSIS Windows (`089ff6f`), panduan packaging (`95c91f3`), dokumentasi README (`11dcbcc`), dan workflow GitHub Actions `release.yml` (`23fb2fe`).
