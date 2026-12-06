# توسعهٔ ClipPulse

برای هر تغییر روی یک شاخهٔ کوتاه با نامی مثل `feature/settings` یا `fix/search-focus` کار کن. در کامیت، نتیجهٔ قابل مشاهده را بنویس. نمونه: `Improve history keyboard focus`.

```sh
git switch -c feature/settings
cargo fmt --check
cargo clippy --locked --offline --all-targets -- -D warnings
cargo test --locked --offline
./scripts/package.sh
git diff --check
```

- منطق تشخیص، CLI و تاریخچه را در Rust نگه دار و فراخوانی‌های AppKit را در `native/` قرار بده.
- هنگام تغییر رابط، پنل را در ظاهر روشن و تیره بررسی کن. جست‌وجو، حالت خالی، فیلتر، حرکت با کلیدهای جهت، و بسته شدن با Esc را هم امتحان کن.
- برای تست کلیپ‌بورد از دادهٔ ساختگی استفاده کن. اگر تغییری به تعمیر مربوط است، ابتدا `fix --dry-run` را بررسی کن.
- برای گزارش باگ، نسخهٔ macOS، معماری مک، رفتار مورد انتظار و قدم‌های تکرار را بنویس. یک گزارش نمونه جایگزین تاریخچهٔ شخصی کلیپ‌بورد یا فایل پایگاه داده است.

ابزار `./scripts/package.sh universal` هر دو معماری را در یک بسته می‌سازد. Workflow بسته‌بندی خروجی DMG و ZIP را به‌عنوان artifact اجرا نگه می‌دارد. مسیر خروجی محلی `dist/` و فایل‌های ساخت `target/` هستند.
