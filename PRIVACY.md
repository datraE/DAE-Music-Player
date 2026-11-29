# Kebijakan Privasi — DAE Music Player (Pemutar Musik)

Terakhir diperbarui: November 2026

Kebijakan Privasi ini menjelaskan bagaimana aplikasi **DAE Music Player** mengakses, menggunakan, dan menyimpan data pengguna.

## 1. Data yang Diakses Melalui Akun Google (Opsional)
Fitur login Google bersifat **opsional**. Jika pengguna memilih menghubungkan akun Google, aplikasi hanya meminta izin (*scope*):
- **`userinfo.email`**: Untuk membaca alamat email akun Google guna menampilkan status akun yang terhubung dan memisahkan profil pengguna.
- **`drive.appdata`**: Untuk membaca dan menyimpan data khusus aplikasi di folder tersembunyi (*Application Data Folder*) pada Google Drive milik pengguna sendiri. Aplikasi **tidak** dapat melihat, membaca, mengubah, atau menghapus file pribadi pengguna lainnya di Google Drive.

Data yang disimpan di *Application Data Folder* Google Drive terbatas pada:
- Informasi profil aplikasi (`profile.json`): alamat email, *username*, bio, foto avatar, dan waktu pembaruan (*timestamp*).
- Riwayat pemutaran lagu (`events_<device_id>.json`): judul, artis, album, durasi, waktu pemutaran, serta ID perangkat lokal.

## 2. Penyimpanan Lokal
Secara default, seluruh file musik diputar secara lokal di perangkat pengguna. Pengaturan aplikasi, playlist, daftar favorit, cache lirik/terjemahan, foto profil lokal, serta riwayat tertunda disimpan di folder data lokal perangkat (`%APPDATA%\pemutar_musik`).

## 3. Penggunaan Layanan Pihak Ketiga
- **Metadata & Lirik / Terjemahan:** Jika pengguna memakai fitur pencarian metadata/lirik atau terjemahan lirik, judul lagu, nama artis, atau teks lirik dapat dikirim ke layanan penyedia metadata/terjemahan (seperti Google Translate, atau penyedia AI seperti Gemini / Groq / OpenAI / OpenRouter apabila pengguna memasukkan API key miliknya sendiri).
- Aplikasi tidak menggunakan layanan iklan maupun pelacak (*analytics/tracking*) pihak ketiga.

## 4. Pembagian dan Keamanan Data
Developer **tidak** memiliki server terpusat dan **tidak** pernah mengumpulkan, melihat, menjual, atau membagikan data Google maupun file lokal pengguna kepada pihak mana pun. Seluruh komunikasi dengan Google menggunakan koneksi terenkripsi (HTTPS) dan autentikasi OAuth 2.0 PKCE.

## 5. Penghapusan Data dan Pencabutan Akses
Pengguna memiliki kendali penuh untuk berhenti menggunakan sinkronisasi dan menghapus data kapan saja:
- Klik tombol **Keluar** di menu *Akun & Pengaturan* dalam aplikasi.
- Cabut akses aplikasi melalui **Akun Google → Keamanan → Koneksi ke aplikasi pihak ketiga**.
- Hapus data lokal di `%APPDATA%\pemutar_musik` pada perangkat pengguna.

## 6. Kontak
geminidd001@gmail.com
