// Kabuğun çalıştığı sistem. Windows'ta kabuk WebView2'de, Linux'ta WebKitGTK'de çizilir; ikisinin
// kullanıcı ajanı sistemi açıkça söyler. Linux'ta bazı özellikler (Chromium eklentileri, DevTools
// protokolü, istek başlığı kuralları, pencere efektleri, PowerShell) yoktur.
export const isLinux = typeof navigator !== "undefined" && /Linux/.test(navigator.userAgent) && !/Android/.test(navigator.userAgent);
