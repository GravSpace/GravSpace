# Panduan Mendapatkan `GOOGLE_CLIENT_ID` dan `GOOGLE_CLIENT_SECRET` (Google Drive Pool)

Dokumen ini menjelaskan cara membuat kredensial **OAuth 2.0 Web Client** di Google Cloud Console agar **GravSpace Google Drive Multi-Account Pool (`/admin/gdrive`)** dapat menghubungkan beberapa akun Google Drive sekaligus, memantau kuota gabungan, merutekan upload ke folder `gDrive`, menjalankan **Sync Drive**, serta menerima data dari bucket S3.

---

## Ringkasan Nilai yang Dibutuhkan

| Item | Nilai |
| --- | --- |
| API yang diaktifkan | **Google Drive API** |
| Application Type | **Web application** |
| OAuth Scope | `https://www.googleapis.com/auth/drive` |
| Redirect URI (Local Dev) | `http://localhost:3000/api/admin/gdrive/oauth/callback` |
| Redirect URI (Backend Langsung) | `http://localhost:8080/api/admin/gdrive/oauth/callback` |
| Redirect URI (Produksi) | `https://<domain-dashboard-anda>/api/admin/gdrive/oauth/callback` |

> [!NOTE]
> Jika Anda membuka dashboard lewat port `3000` (Vite / Nitro SSR), gunakan origin port `3000` di Authorized Redirect URI karena browser mengirim request OAuth ke `<window.location.origin>/api/admin/gdrive/oauth/callback`.

---

## Langkah 1 — Buat / Pilih Project di Google Cloud Console

1. Buka [Google Cloud Console](https://console.cloud.google.com/) dan masuk dengan akun Google utama Anda (tidak harus akun yang sama dengan akun Drive tujuan penyimpanan).
2. Di bilah atas, klik pemilih project → **New Project**.
3. Isi nama project (misalnya `GravSpace gDrive Pool`) lalu klik **Create**, kemudian pastikan project baru tersebut sudah terpilih.

---

## Langkah 2 — Aktifkan Google Drive API

1. Buka menu **APIs & Services** → **Library** (atau **Enabled APIs & services** → **+ Enable APIs and Services**).
2. Cari **Google Drive API**.
3. Klik hasil **Google Drive API**, lalu tekan **Enable**.

---

## Langkah 3 — Konfigurasi OAuth Consent Screen

1. Masuk ke **Google Auth Platform** → **Overview / Branding** (atau **APIs & Services** → **OAuth consent screen**).
2. Klik **Get Started**:
   - **App name**: misalnya `GravSpace Drive Gateway`
   - **User support email**: pilih email Anda
   - **Audience / User type**:
     - Pilih **External** jika ingin menghubungkan beberapa akun **Gmail pribadi** (`@gmail.com`).
     - Pilih **Internal** jika semua akun berasal dari organisasi **Google Workspace** yang sama.
   - **Developer contact email**: isi email Anda → **Save and Continue**.
3. Pada menu **Data Access / Scopes**:
   - Klik **Add or remove scopes**.
   - Tambahkan scope **`https://www.googleapis.com/auth/drive`** (*See, edit, create, and delete all of your Google Drive files*).
   - Klik **Update** lalu **Save**.
4. Pada menu **Audience / Test users** *(khusus mode **External** yang masih berstatus **Testing**)*:
   - Klik **+ Add users**.
   - Masukkan **seluruh alamat email Google** yang ingin Anda gabungkan kuotanya ke GravSpace (Google memberi limit hingga 100 test user dalam mode Testing; akun yang tidak didaftarkan di sini akan ditolak dengan error `Access blocked: ... has not completed the Google verification process`).
   - Klik **Save**.

---

## Langkah 4 — Buat OAuth 2.0 Client ID & Client Secret

1. Masuk ke **Google Auth Platform** → **Clients** (atau **APIs & Services** → **Credentials**).
2. Klik **+ Create Client** / **Create Credentials** → **OAuth client ID**.
3. Pilih **Application type**: **`Web application`**.
4. Isi **Name**: misalnya `GravSpace Web Client`.
5. Pada **Authorized JavaScript origins**, tambahkan origin tempat dashboard dibuka:
   - `http://localhost:3000` (local dev)
   - `https://space.domainanda.com` (produksi)
6. Pada **Authorized redirect URIs**, tambahkan URI callback persis seperti berikut:
   - Local dev: `http://localhost:3000/api/admin/gdrive/oauth/callback`
   - Produksi: `https://space.domainanda.com/api/admin/gdrive/oauth/callback`
7. Klik **Create**.
8. Salin **Client ID** (`...apps.googleusercontent.com`) dan **Client Secret** (`GOCSPX-...`). Anda juga bisa klik **Download JSON** untuk arsip.

---

## Langkah 5 — Pasang Kredensial di GravSpace

Pilih salah satu cara berikut:

### Opsi A — Via File `.env` / Docker Compose (Disarankan)

Tambahkan ke file `.env` Anda:

```env
GDRIVE_DATABASE_URL=./db/gdrive.db
GOOGLE_CLIENT_ID=1234567890-xxxxxxxxxxxxxxxx.apps.googleusercontent.com
GOOGLE_CLIENT_SECRET=GOCSPX-xxxxxxxxxxxxxxxxxxxxxxxx
```

Lalu jalankan ulang backend / compose:

```bash
docker compose up -d
```

### Opsi B — Langsung dari Dashboard UI (`/admin/gdrive`)

1. Buka halaman **Google Drive Pool** di sidebar dashboard (`/admin/gdrive`).
2. Klik **Connect Account** (atau **Pool Settings**).
3. Masukkan **Google Client ID** dan **Google Client Secret** langsung pada form (disimpan terenkripsi **AES-256-GCM** di `./db/gdrive.db`), lalu klik **Sign in with Google** untuk menghubungkan akun satu per satu.

---

## Langkah 6 — Opsi Fallback: Mendapatkan Refresh Token Secara Manual (Untuk Server LAN / Tanpa Domain HTTPS)

Google menolak Redirect URI yang memakai IP privat seperti `http://192.168.1.50:3000/...`. Jika GravSpace hanya diakses lewat IP LAN lokal tanpa domain:

1. Di Google Cloud Console, tambahkan sementara Redirect URI berikut ke **OAuth Client** Anda:
   ```text
   https://developers.google.com/oauthplayground
   ```
2. Buka [Google OAuth 2.0 Playground](https://developers.google.com/oauthplayground/).
3. Klik ikon **Settings (gerigi kanan atas)** → centang **Use your own OAuth credentials** → isi **OAuth Client ID** & **OAuth Client secret** milik Anda.
4. Di panel kiri (*Step 1*), masukkan scope:
   ```text
   https://www.googleapis.com/auth/drive
   ```
   Klik **Authorize APIs** lalu login dengan akun Google yang ingin dihubungkan.
5. Pada *Step 2*, klik **Exchange authorization code for tokens**, lalu salin **`refresh_token`** (`1//...`).
6. Di dashboard GravSpace (`/admin/gdrive`) → klik **Connect Account** → buka tab **Refresh Token** → tempel `refresh_token` tersebut → klik **Connect Account**.

Ulangi langkah 4–6 untuk akun Google ke-2, ke-3, dan seterusnya hingga kuota gabungan terbentuk di **Quota Tracker**.
