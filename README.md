# جبر

[English](README.en.md) · [دانلود آخرین نسخه](https://github.com/amirHosseinM-7/jabr/releases/latest)

جبر یک برنامهٔ دسکتاپ برای حل معادله و وارون‌کردن تابع است؛ بدون اینترنت و بدون نصب چیز اضافه. رابطش فارسی است و با `--en` انگلیسی می‌شود. برای ویندوز، مک و لینوکس نسخهٔ آماده دارد.

## چه کارهایی می‌کند

- معادلات خطی، درجه دوم، سوم و چهارم را دقیق حل می‌کند؛ درجه‌های بالاتر را با تجزیه و در صورت نیاز روش عددی.
- معادلات رادیکالی، گویا و دستگاه معادلات خطی.
- معادلات لگاریتمی و نمایی: `log(x) = 2`، `ln(x) + ln(x-1) = ln(2)`، `2^x = 8`، `e^(2x-1) = 7`، `e^x + e^(-x) = 2`.
- معادلات مثلثاتی با جواب کلی: `sin(x) = 1/2`، `tan(x) = sqrt(3)`، `sin(2x) = 1/2`، `2sin^2(x) - 3sin(x) + 1 = 0`، `sin(x) + cos(x) = 1`.
- وارون تابع: خطی، درجه دوم (دو شاخه با دامنه و برد)، کسری، توانی، رادیکالی و کسریِ درجه دوم.
- نمودار هر معادله یا دستگاه، با شبکه و اعداد محورها، نقاط جواب و امکان دیدن مختصات زیر نشانگر.
- مراحل حل، تاریخچه، کپی نتیجه، و متن فارسی و ریاضی با فونت‌های داخلی.

## دانلود

از [صفحهٔ انتشار](https://github.com/amirHosseinM-7/jabr/releases/latest) فایل مناسب سیستم‌عامل خود را بگیرید:

| سیستم‌عامل | فایل |
| --- | --- |
| Windows 10/11 (x64) | `jabr-v…-windows-x86_64.zip` |
| macOS Apple Silicon | `jabr-v…-macos-aarch64.tar.gz` |
| macOS Intel | `jabr-v…-macos-x86_64.tar.gz` |
| Linux x86_64 | `jabr-v…-linux-x86_64.tar.gz` |
| Linux aarch64 | `jabr-v…-linux-aarch64.tar.gz` |

هش SHA-256 همهٔ فایل‌ها در `checksums.txt` هست.

**ویندوز:** فایل ZIP را کامل استخراج کنید و روی `jabr.exe` دوبار کلیک کنید. اگر SmartScreen هشدار داد، **More info → Run anyway** را بزنید. در PowerShell با `.\jabr.exe` اجرا کنید (نقطه و بک‌اسلش لازم است).

**مک:**

```bash
tar -xzf jabr-v…-macos-aarch64.tar.gz
cd jabr-v…-macos-aarch64
xattr -d com.apple.quarantine jabr   # فقط اگر Gatekeeper جلوی اجرا را گرفت
./jabr
```

**لینوکس:**

```bash
tar -xzf jabr-v…-linux-x86_64.tar.gz
cd jabr-v…-linux-x86_64
chmod +x jabr
./jabr
```

یک نشست گرافیکی (X11 یا Wayland) لازم است. در سیستم‌های مینیمال ممکن است `libxkbcommon`، `libwayland` و `libx11` نصب نباشند.

## استفاده

با کلید بالای پنجره بین **حل معادله** و **وارون تابع** جابه‌جا شوید.

```text
2x + 3 = 11
x^2 - 5x + 6 = 0
sqrt(x + 3) = x - 3
(2x + 1)/(x - 3) = 4
log(x) = 2
e^(2x - 1) = 7
sin(x) = 1/2
sin(x)^2 + cos(x)^2 = 1
x + y = 5; x - y = 1

f(x) = 2x + 3
f(x) = x^2 - 5x + 6
f(x) = sqrt(x + 3)
```

نحو ساده است: `^` یا `**` برای توان، ضرب ضمنی مثل `2x` و `3(x+1)`، و علامت‌های `√` و `²`. اعداد اعشاری به کسر دقیق تبدیل می‌شوند.

گزینه‌های خط فرمان: `--en` برای انگلیسی، `--fa` برای فارسی، `--version` و `--help`.

## ساخت از سورس

Rust پایدار کافی است:

```bash
git clone https://github.com/amirHosseinM-7/jabr.git
cd jabr
cargo test --locked
cargo run --release
```

هر تگ `v…` روی GitHub Actions برای هر پنج هدف بیلد می‌گیرد و فایل‌ها را همراه `checksums.txt` به انتشار همان تگ می‌چسباند.
