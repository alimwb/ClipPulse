#import <AppKit/AppKit.h>
#include <stdbool.h>
#include <stdint.h>

typedef void (*CPReader)(void *ctx, const char *kind, const char *text, size_t textLen,
                        const char *source, bool remote, const char *format,
                        const uint8_t *data, size_t size, uint32_t width, uint32_t height);
typedef void (*CPRow)(void *ctx, int64_t id, const char *kind, const char *preview,
                     const char *source, bool remote, bool pinned, const char *alias, const char *detail);
typedef void (*CPBytes)(void *ctx, const uint8_t *bytes, size_t len);

int cp_ui_run(void);
int64_t cp_change_count(void);
int64_t cp_verify_count(void);
bool cp_clipboard_check(void);
int cp_wifi(char *name, size_t len);
int cp_bluetooth(void);
int cp_snapshot(int64_t expected, bool verify, const char *excluded, void *ctx, CPReader callback);
bool cp_write(const char *kind, const uint8_t *text, size_t len, const char *format, const uint8_t *data, size_t size);
bool cp_transform(const char *action, const uint8_t *text, size_t len, void *ctx, CPBytes callback);

char *cp_history_list(const char *query, const char *filter, void *ctx, CPRow callback);
char *cp_history_action(int64_t id, const char *action, const char *arg);
char *cp_history_text(int64_t id);
char *cp_history_image(int64_t id, void *ctx, CPBytes callback);
char *cp_doctor(bool fix, bool deep);
char *cp_watch_tick(int64_t *last);
int64_t cp_pause_value(void);
void cp_release(char *value);
