/*
 * Kuzgun — WebKitGTK web süreci eklentisi (yalnızca Linux).
 *
 * WebKitGTK istek başlıklarını yalnızca web sürecinin içinden ("send-request" sinyali) değiştirmeye izin verir.
 * Bu küçük eklenti araç panelindeki başlık kurallarını uygular: her istekte, adresin sunucusu kurala uyuyorsa
 * başlığı koyar ya da siler. Kurallar Kuzgun'dan GVariant olarak gelir: a(sbss) = (sunucu, sil mi, ad, değer).
 *   - açılışta: webkit_web_context_set_web_extensions_initialization_user_data
 *   - değişince: "kuzgun-rules" kullanıcı mesajı
 * Sunucu eşleşmesi tools.rs'teki host_matches ile aynıdır: "" ya da "*" her yer, "example.com" alt alanları da kapsar.
 * Eklenti istekleri engellemez, gövdeye dokunmaz, Kuzgun'a veri göndermez.
 */
#include <string.h>
#include <webkit2/webkit-web-extension.h>

typedef struct {
    char *host;
    gboolean remove;
    char *name;
    char *value;
} Rule;

static GPtrArray *rules;

static void rule_free(gpointer p) {
    Rule *r = p;
    g_free(r->host);
    g_free(r->name);
    g_free(r->value);
    g_free(r);
}

static void set_rules(GVariant *v) {
    GPtrArray *next = g_ptr_array_new_with_free_func(rule_free);
    if (v && g_variant_is_of_type(v, G_VARIANT_TYPE("a(sbss)"))) {
        GVariantIter it;
        const char *host, *name, *value;
        gboolean remove;
        g_variant_iter_init(&it, v);
        while (g_variant_iter_next(&it, "(&sb&s&s)", &host, &remove, &name, &value)) {
            if (!name[0]) continue;
            Rule *r = g_new0(Rule, 1);
            /* "*.example.com" ile "example.com" aynı anlamda. */
            const char *h = g_str_has_prefix(host, "*.") ? host + 2 : host;
            char *trimmed = g_strstrip(g_strdup(h));
            r->host = g_ascii_strdown(trimmed, -1);
            g_free(trimmed);
            r->remove = remove;
            r->name = g_strdup(name);
            r->value = g_strdup(value);
            g_ptr_array_add(next, r);
        }
    }
    if (rules) g_ptr_array_unref(rules);
    rules = next;
}

static gboolean host_matches(const char *host, const char *pattern) {
    if (!pattern[0] || strcmp(pattern, "*") == 0) return TRUE;
    if (!host) return FALSE;
    if (g_ascii_strcasecmp(host, pattern) == 0) return TRUE;
    size_t hl = strlen(host), pl = strlen(pattern);
    return hl > pl + 1 && host[hl - pl - 1] == '.' && g_ascii_strcasecmp(host + hl - pl, pattern) == 0;
}

static gboolean on_send_request(WebKitWebPage *page, WebKitURIRequest *request, WebKitURIResponse *redirect,
                                gpointer data) {
    (void)page, (void)redirect, (void)data;
    if (!rules || rules->len == 0) return FALSE;
    SoupMessageHeaders *headers = webkit_uri_request_get_http_headers(request);
    if (!headers) return FALSE;
    GUri *uri = g_uri_parse(webkit_uri_request_get_uri(request), G_URI_FLAGS_NONE, NULL);
    const char *host = uri ? g_uri_get_host(uri) : NULL;
    for (guint i = 0; i < rules->len; i++) {
        Rule *r = g_ptr_array_index(rules, i);
        if (!host_matches(host, r->host)) continue;
        if (r->remove)
            soup_message_headers_remove(headers, r->name);
        else
            soup_message_headers_replace(headers, r->name, r->value);
    }
    if (uri) g_uri_unref(uri);
    return FALSE; /* isteği engelleme, yalnızca başlıkları değiştir */
}

static void on_page_created(WebKitWebExtension *ext, WebKitWebPage *page, gpointer data) {
    (void)ext, (void)data;
    g_signal_connect(page, "send-request", G_CALLBACK(on_send_request), NULL);
}

static gboolean on_user_message(WebKitWebExtension *ext, WebKitUserMessage *msg, gpointer data) {
    (void)ext, (void)data;
    if (g_strcmp0(webkit_user_message_get_name(msg), "kuzgun-rules") != 0) return FALSE;
    set_rules(webkit_user_message_get_parameters(msg));
    return TRUE;
}

G_MODULE_EXPORT void webkit_web_extension_initialize_with_user_data(WebKitWebExtension *ext, GVariant *data) {
    set_rules(data);
    g_signal_connect(ext, "page-created", G_CALLBACK(on_page_created), NULL);
    g_signal_connect(ext, "user-message-received", G_CALLBACK(on_user_message), NULL);
}
