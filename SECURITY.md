# Güvenlik politikası

Kuzgun gizlilik ve güvenlik odaklı bir tarayıcıdır; açık bildirimlerini çok ciddiye alıyoruz.

## Desteklenen sürümler
Yalnızca **en son sürüm** güvenlik güncellemesi alır. Kuzgun otomatik güncellemeyle (Ayarlar → Genel → Güncellemeler)
güncel tutulabilir.

## Açık bildirmek
**Güvenlik açıklarını herkese açık issue olarak bildirme.** Bunun yerine:

1. Deponun **Security** sekmesine git → **Report a vulnerability** (GitHub'ın özel bildirim formu).
2. Açığı, etkisini ve yeniden üretme adımlarını yaz; mümkünse kavram kanıtı ekle.

Bildirimi 7 gün içinde yanıtlamayı, doğrulanan açıkları düzeltip sürüm yayımlamayı ve istersen seni teşekkür
notunda anmayı hedefliyoruz. Düzeltme yayımlanana kadar ayrıntıları gizli tutman rica edilir.

## Kapsam
Özellikle ilgilendiğimiz konular:
- Web sayfalarının kabuğa (Tauri IPC) ya da terminale erişebilmesi
- Ağ modlarında (Tor, WireGuard, Anti-DPI, proxy) IP/DNS sızıntısı ya da doğrudan bağlantıya düşme
- Şifreli yerel verilerin (DPAPI) açığa çıkması
- Güncelleme imzası doğrulamasının atlatılması
- Eklenti/modül/kullanıcı betiği yalıtımının aşılması

Kapsam dışı: Chromium/WebView2'nin kendi açıkları (Microsoft'a bildir), kullanıcının kendi kurduğu modüllerin
yaptıkları (modüller bilerek tam yetkiyle çalışır), parmak izinin Tor Browser düzeyinde tek tipleştirilememesi
(README'de belirtilen bilinen sınır).
