package ir.jabr.app;

import android.app.Activity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.graphics.Color;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.view.View;
import android.view.WindowInsets;
import android.view.Window;
import android.webkit.JavascriptInterface;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;

import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.util.HashMap;
import java.util.Map;

/**
 * Offline shell around the Jabr web bundle.
 *
 * <p>The Rust interface is compiled to WebAssembly and stored under
 * {@code assets/web}.  Rather than loading it from {@code file://} (where
 * fetch, WebAssembly streaming and the async clipboard API are restricted),
 * this activity serves the assets on a private {@code https://jabr.local/}
 * origin through {@link WebViewClient#shouldInterceptRequest}.  Nothing ever
 * touches the network and the app holds no INTERNET permission.</p>
 */
public class MainActivity extends Activity {
    private static final String HOST = "jabr.local";
    private static final String BASE_URL = "https://" + HOST + "/";
    private static final String ASSET_ROOT = "web";

    private WebView webView;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);

        Window window = getWindow();
        int background = Color.parseColor("#070A11");
        window.setStatusBarColor(background);
        window.setNavigationBarColor(background);
        if (android.os.Build.VERSION.SDK_INT >= 30) {
            window.setStatusBarContrastEnforced(false);
            window.setNavigationBarContrastEnforced(false);
        }
        window.getDecorView().setBackgroundColor(background);

        webView = new WebView(this);
        webView.setBackgroundColor(background);
        webView.setOverScrollMode(View.OVER_SCROLL_NEVER);
        webView.setVerticalScrollBarEnabled(false);
        webView.setHorizontalScrollBarEnabled(false);

        WebSettings settings = webView.getSettings();
        settings.setJavaScriptEnabled(true);
        // The interface keeps no web storage; disabling it saves a little
        // memory and avoids creating a WebView storage directory.
        settings.setDomStorageEnabled(false);
        settings.setAllowFileAccess(false);
        settings.setAllowContentAccess(false);
        settings.setSupportZoom(false);
        settings.setBuiltInZoomControls(false);
        settings.setDisplayZoomControls(false);
        settings.setTextZoom(100);
        settings.setMediaPlaybackRequiresUserGesture(true);
        settings.setSupportMultipleWindows(false);
        settings.setJavaScriptCanOpenWindowsAutomatically(false);
        // The app is fully offline, so Safe Browsing lookups only add startup
        // work and memory without ever protecting a network request.
        settings.setSafeBrowsingEnabled(false);
        // The assets are bundled and immutable; let WebView keep its compiled
        // code cache instead of recompiling the WebAssembly module each launch.
        settings.setCacheMode(WebSettings.LOAD_DEFAULT);

        // While the activity is in the background the WebView renderer drops
        // to the OS's least-important priority, allowing it to be reclaimed
        // under memory pressure instead of pinning tens of megabytes alive.
        webView.setRendererPriorityPolicy(WebView.RENDERER_PRIORITY_BOUND, true);

        webView.setWebViewClient(new AssetClient());
        webView.addJavascriptInterface(new ClipboardBridge(), "AndroidClipboard");
        setContentView(webView);

        // Android 15 forces edge-to-edge layouts for apps targeting API 35.
        // Pad the WebView by the system bars and the on-screen keyboard so
        // nothing is drawn under the status bar, navigation bar or IME.
        if (Build.VERSION.SDK_INT >= 30) {
            window.setDecorFitsSystemWindows(false);
            window.setStatusBarColor(Color.TRANSPARENT);
            window.setNavigationBarColor(Color.TRANSPARENT);
            webView.setOnApplyWindowInsetsListener((view, insets) -> {
                android.graphics.Insets bars =
                        insets.getInsets(
                                WindowInsets.Type.systemBars()
                                        | WindowInsets.Type.displayCutout()
                                        | WindowInsets.Type.ime());
                view.setPadding(0, bars.top, 0, bars.bottom);
                return WindowInsets.CONSUMED;
            });
        }

        if (savedInstanceState != null) {
            webView.restoreState(savedInstanceState);
        } else {
            webView.loadUrl(BASE_URL + "index.html");
        }
    }

    @Override
    protected void onSaveInstanceState(Bundle outState) {
        super.onSaveInstanceState(outState);
        if (webView != null) {
            webView.saveState(outState);
        }
    }

    @Override
    protected void onPause() {
        if (webView != null) {
            webView.onPause();
            webView.pauseTimers();
        }
        super.onPause();
    }

    @Override
    protected void onResume() {
        super.onResume();
        if (webView != null) {
            webView.resumeTimers();
            webView.onResume();
        }
    }

    @Override
    @SuppressWarnings("deprecation")
    public void onBackPressed() {
        if (webView != null && webView.canGoBack()) {
            webView.goBack();
        } else {
            super.onBackPressed();
        }
    }

    @Override
    protected void onDestroy() {
        if (webView != null) {
            webView.removeJavascriptInterface("AndroidClipboard");
            webView.destroy();
            webView = null;
        }
        super.onDestroy();
    }

    /** Exposed to JavaScript as {@code window.AndroidClipboard}. */
    private final class ClipboardBridge {
        @JavascriptInterface
        public void copy(final String text) {
            runOnUiThread(() -> {
                ClipboardManager clipboard =
                        (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
                if (clipboard != null) {
                    clipboard.setPrimaryClip(ClipData.newPlainText("Jabr", text));
                }
            });
        }
    }

    private final class AssetClient extends WebViewClient {
        @Override
        public WebResourceResponse shouldInterceptRequest(
                WebView view, WebResourceRequest request) {
            Uri uri = request.getUrl();
            if (uri == null || !HOST.equals(uri.getHost())) {
                return empty("text/plain", 403, "Forbidden");
            }

            String path = uri.getPath();
            if (path == null || path.isEmpty() || path.equals("/")) {
                path = "/index.html";
            }
            if (path.contains("..") || path.contains("\\")) {
                return empty("text/plain", 404, "Not Found");
            }

            String assetPath = ASSET_ROOT + path;
            try {
                InputStream stream = getAssets().open(assetPath);
                String mime = mimeType(path);
                String encoding = isTextual(mime) ? "utf-8" : null;
                WebResourceResponse response =
                        new WebResourceResponse(mime, encoding, stream);
                // Always revalidate from the bundled assets so an app update
                // cannot serve a stale page, while WebView is still allowed to
                // keep its compiled WebAssembly code cache between launches.
                Map<String, String> headers = new HashMap<>();
                headers.put("Cache-Control", "no-cache");
                response.setResponseHeaders(headers);
                return response;
            } catch (IOException error) {
                return empty("text/plain", 404, "Not Found");
            }
        }

        @Override
        public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
            Uri uri = request.getUrl();
            return uri == null || !HOST.equals(uri.getHost());
        }
    }

    private static WebResourceResponse empty(String mime, int status, String reason) {
        return new WebResourceResponse(
                mime, "utf-8", status, reason, null, new ByteArrayInputStream(new byte[0]));
    }

    private static boolean isTextual(String mime) {
        return mime.startsWith("text/")
                || mime.equals("application/json")
                || mime.equals("image/svg+xml");
    }

    private static String mimeType(String path) {
        String lower = path.toLowerCase(java.util.Locale.ROOT);
        if (lower.endsWith(".html") || lower.endsWith(".htm")) {
            return "text/html";
        }
        if (lower.endsWith(".js") || lower.endsWith(".mjs")) {
            return "text/javascript";
        }
        if (lower.endsWith(".wasm")) {
            return "application/wasm";
        }
        if (lower.endsWith(".css")) {
            return "text/css";
        }
        if (lower.endsWith(".svg")) {
            return "image/svg+xml";
        }
        if (lower.endsWith(".png")) {
            return "image/png";
        }
        if (lower.endsWith(".json")) {
            return "application/json";
        }
        return "application/octet-stream";
    }
}
