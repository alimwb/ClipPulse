<div align="center">
  <img src="assets/ClipPulse.png" width="116" height="116" alt="ClipPulse logo">
  <h1>ClipPulse</h1>
</div>

ابزار منوبار مک برای بررسی **Universal Clipboard** و جست‌وجو در تاریخچهٔ محلی کلیپ‌بورد. موتور با Rust 2024 نوشته شده و رابط از AppKit استفاده می‌کند. ClipPulse روی macOS 13 به بعد اجرا می‌شود و برای ساخت به Visual Studio نیاز ندارد.

## نصب و اجرا

۱. فایل `ClipPulse.dmg` را در Finder باز کن و **ClipPulse** را روی **Applications** بکش.
۲. از پوشهٔ Applications، برنامهٔ **ClipPulse** را باز کن. آیکن آن در منوبار ظاهر می‌شود.
۳. برای باز کردن تاریخچه، روی آیکن کلیک کن یا `⌘⇧V` بزن. برای خروج کامل، روی آیکن راست‌کلیک یا Control‑click کن و **Quit ClipPulse** را بزن. خروج، ضبط تاریخچه و میان‌بر سراسری را متوقف می‌کند.

اگر نسخهٔ قبلی از پوشهٔ پروژه باز است، قبل از اجرای نسخهٔ نصب‌شده از منوی **…** در آن نسخه **Quit ClipPulse** را بزن. اگر اجرای خودکار در ورود از نسخهٔ قبلی فعال شده، آن را یک بار در نسخهٔ نصب‌شده خاموش و دوباره روشن کن تا مسیر نسخهٔ نصب‌شده ثبت شود.

تاریخچه از تغییر بعدی کلیپ‌بورد ثبت می‌شود. اگر macOS برای خواندن کلیپ‌بورد اجازه خواست، می‌توانی آن را از تنظیمات سیستم مدیریت کنی.

- **Check** وضعیت Wi‑Fi، Bluetooth، Handoff، فرایندهای مرتبط، فایروال و کلیپ‌بورد محلی را بررسی می‌کند. اگر نشانه‌ای از VPN با مسیر IPv4 پیدا کند، هشدار می‌دهد.
- **Fix Handoff** ترجیحات Handoff را فعال می‌کند و فرایندهای مرتبطِ کاربر را برای راه‌اندازی دوباره متوقف می‌کند. گزارش، وضعیت و PIDهای قبل و بعد را نشان می‌دهد.
- **Verify** تا ۱۵ ثانیه منتظر نشانگر Universal Clipboard می‌ماند. یک کلمهٔ معمولی روی آیفون کپی کن.
- از **…** می‌توان ضبط را موقتاً متوقف کرد، اجرای خودکار در ورود را تنظیم کرد یا به برنامه اجازهٔ الصاق خودکار داد. بدون مجوز Accessibility، انتخاب یک مورد آن را برای `⌘V` در کلیپ‌بورد قرار می‌دهد.

تاریخچه متن، لینک، کد، رنگ، تصویر و ارجاع به فایل را ثبت می‌کند. فیلترها و جست‌وجو در بالای فهرست‌اند. منوی راست‌کلیک تبدیل JSON، URL و Base64، حذف فاصله‌های اضافی، ویرایش پیش از الصاق، نام مستعار، و ذخیرهٔ تصویر را ارائه می‌دهد.

| میان‌بر | کار |
| --- | --- |
| `⌘⇧V` | باز یا بستن پنل |
| `↑` / `↓` | تغییر انتخاب |
| `Enter` / `⇧Enter` | الصاق / الصاق متن ساده |
| `⌘1` تا `⌘9` | الصاق یکی از ۹ مورد اول |
| `⌘P` / `⌘⌫` | سنجاق کردن / حذف مورد |
| `Tab` / `⇧Tab` | فیلتر بعدی / قبلی |
| `Esc` | بستن پنل |

## پیش‌نمایش

پنل به‌صورت خودکار از ظاهر روشن یا تیرهٔ macOS پیروی می‌کند. تصاویر زیر با تاریخچهٔ نمونه ساخته شده‌اند.

<p align="center">
  <img src="docs/images/panel-light.png" width="350" alt="ClipPulse in light appearance">
  <img src="docs/images/panel-dark.png" width="350" alt="ClipPulse in dark appearance">
</p>

## از ترمینال

برای نسخهٔ نصب‌شده، این فرمان‌ها را در ترمینال اجرا کن:

```sh
CLI=/Applications/ClipPulse.app/Contents/MacOS/clippulse
"$CLI" check
"$CLI" fix --dry-run
"$CLI" verify
"$CLI" history search "snippet"
"$CLI" history config
```

`"$CLI" --help` فرمان‌ها را نمایش می‌دهد. `watch` زمانی کاربرد دارد که ضبط را از ترمینال اجرا می‌کنی. `fix --deep` مجوز مدیر می‌خواهد و ممکن است Wi‑Fi و بلوتوث را موقتاً قطع کند.

## ساخت و آزمون

به Rust stable با پشتیبانی از Edition 2024 و ابزار خط فرمان اپل نیاز داری. اگر `xcrun` SDK مک را پیدا نکرد، در ترمینال `xcode-select --install` را اجرا کن.

```sh
cargo fmt --check
cargo clippy --locked --offline --all-targets -- -D warnings
cargo test --locked --offline
./scripts/package.sh
```

اسکریپت بسته‌بندی `dist/ClipPulse.app` را برای معماری مک فعلی می‌سازد و امضای محلی را بررسی می‌کند. برای بستهٔ Apple Silicon و Intel، هر دو target را نصب کن و `./scripts/package.sh universal` را اجرا کن:

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
./scripts/package.sh universal
```

برای ساخت بستهٔ نصب `dist/ClipPulse.dmg`، `./scripts/package-dmg.sh` را اجرا کن. برای بستهٔ نصب Universal، همان اسکریپت را با آرگومان `universal` اجرا کن. بستهٔ محلی برای نصب روی مک ساخته می‌شود و گواهی توزیع Apple Developer ID ندارد.

برای بازتولید لوگو و آیکن Finder از منبع برداری Swift، `./scripts/make-icon.sh` را اجرا کن.

| مسیر | محتوا |
| --- | --- |
| `src/` | CLI، تشخیص و تعمیر Handoff، جست‌وجو و ذخیرهٔ SQLite |
| `native/` | رابط AppKit، NSPasteboard و یکپارچگی با macOS |
| `assets/` | لوگوی PNG و آیکن ICNS |
| `scripts/` | تولید آیکن و بسته‌بندی برنامه |
| `.github/workflows/` | آزمون دو معماری و ساخت بستهٔ Universal |
| [CONTRIBUTING.md](CONTRIBUTING.md) | شیوهٔ توسعه و بازبینی |
| [ROADMAP.md](docs/ROADMAP.md) | فهرست فیچرهای پیشنهادی به ترتیب اولویت |

## حریم خصوصی و محدودیت‌ها

داده‌ها در `~/Library/Application Support/ClipPulse` ذخیره می‌شوند. فایل SQLite و PNGها مجوز `0600` و پوشه‌ها مجوز `0700` دارند. مقدار پیش‌فرض ۵۰۰ آیتم و ۳۰ روز سابقهٔ سنجاق‌نشده است. با `history config retention-days 0` انقضا را غیرفعال کن یا از `history config max-items 250` برای تغییر سقف استفاده کن.

ClipPulse نشانگرهای محرمانهٔ کلیپ‌بورد و شناسهٔ برنامهٔ جلویی را قبل از خواندن داده بررسی می‌کند. کپی حساس بدون نشانگر ممکن است قابل تشخیص نباشد. برای چنین مواردی، پیش از کپی از Pause استفاده کن. در اجرای ترمینالی، شناسه‌های اضافی را می‌توان با `CLIPPULSE_EXCLUDE` و جداکنندهٔ ویرگول تعریف کرد.

تشخیص VPN بر اساس نشانه‌های مسیر IPv4 است. نشانگر Remote گزارش macOS از کلیپ‌بورد راه دور را تأیید می‌کند. برای تأیید عملی انتقال، متن را در مک Paste کن.
