#import "bridge.h"
#import <ApplicationServices/ApplicationServices.h>
#import <Carbon/Carbon.h>

static NSString *CPTake(char *value) {
    if (!value) return nil;
    NSString *string = [NSString stringWithUTF8String:value];
    cp_release(value);
    return string;
}

static NSString *CPValue(const char *text) {
    return text ? ([NSString stringWithUTF8String:text] ?: @"") : @"";
}

static void CPAddRow(void *context, int64_t ident, const char *kind, const char *preview,
                     const char *source, bool remote, bool pinned, const char *alias, const char *detail) {
    NSMutableArray *rows = (__bridge NSMutableArray *)context;
    [rows addObject:@{@"id": @(ident), @"kind": CPValue(kind), @"preview": CPValue(preview),
                      @"source": CPValue(source), @"remote": @(remote), @"pinned": @(pinned),
                      @"alias": CPValue(alias), @"detail": CPValue(detail)}];
}

static void CPImageBytes(void *context, const uint8_t *bytes, size_t length) {
    NSMutableData *data = (__bridge NSMutableData *)context;
    if (length) [data appendBytes:bytes length:length];
}

static BOOL CPDark(NSAppearance *appearance) {
    return [[appearance bestMatchFromAppearancesWithNames:@[NSAppearanceNameAqua, NSAppearanceNameDarkAqua]]
        isEqualToString:NSAppearanceNameDarkAqua];
}

@interface CPPanelSurface : NSView
@end

@implementation CPPanelSurface
- (BOOL)isOpaque { return YES; }
- (void)drawRect:(NSRect)dirty {
    NSColor *surface = CPDark(self.effectiveAppearance)
        ? [NSColor colorWithSRGBRed:0.105 green:0.105 blue:0.135 alpha:1]
        : [NSColor colorWithSRGBRed:0.958 green:0.957 blue:0.977 alpha:1];
    [surface setFill];
    NSRectFill(dirty);
}
@end

@interface CPPrimaryButton : NSButton
@end

@implementation CPPrimaryButton
- (NSSize)intrinsicContentSize {
    NSSize size = [super intrinsicContentSize];
    return NSMakeSize(MAX(size.width + 16, 104), 25);
}
- (void)drawRect:(NSRect)dirty {
    (void)dirty;
    NSBezierPath *shape = [NSBezierPath bezierPathWithRoundedRect:NSInsetRect(self.bounds, 0, 0.5)
                                                        xRadius:6 yRadius:6];
    NSColor *fill = !self.enabled ? [NSColor colorWithWhite:0.44 alpha:1] :
        self.cell.highlighted ? [NSColor colorWithSRGBRed:0.25 green:0.18 blue:0.62 alpha:1] :
        [NSColor colorWithSRGBRed:0.34 green:0.25 blue:0.78 alpha:1];
    [fill setFill];
    [shape fill];
    NSDictionary *style = @{NSFontAttributeName: [NSFont systemFontOfSize:12 weight:NSFontWeightSemibold],
                            NSForegroundColorAttributeName: NSColor.whiteColor};
    NSSize size = [self.title sizeWithAttributes:style];
    [self.title drawAtPoint:NSMakePoint((NSWidth(self.bounds) - size.width) / 2,
                                       (NSHeight(self.bounds) - size.height) / 2) withAttributes:style];
}
- (void)drawFocusRingMask {
    [[NSBezierPath bezierPathWithRoundedRect:self.bounds xRadius:6 yRadius:6] fill];
}
- (NSRect)focusRingMaskBounds { return self.bounds; }
@end

static NSColor *CPAccent(void) {
    return [NSColor colorWithName:@"ClipPulseAccent" dynamicProvider:^NSColor *(NSAppearance *appearance) {
        return CPDark(appearance) ? [NSColor colorWithSRGBRed:0.69 green:0.65 blue:1 alpha:1]
                                  : [NSColor colorWithSRGBRed:0.30 green:0.23 blue:0.73 alpha:1];
    }];
}

static NSTextField *CPLabel(NSString *text, CGFloat size, NSFontWeight weight, NSColor *color) {
    NSTextField *label = [NSTextField labelWithString:text];
    label.font = [NSFont systemFontOfSize:size weight:weight];
    label.textColor = color;
    label.lineBreakMode = NSLineBreakByTruncatingTail;
    return label;
}

static void CPConstrainSize(NSView *view, CGFloat width, CGFloat height) {
    [view.widthAnchor constraintEqualToConstant:width].active = YES;
    [view.heightAnchor constraintEqualToConstant:height].active = YES;
}

static NSImage *CPBrandImage(void) {
    NSURL *url = [NSBundle.mainBundle URLForResource:@"ClipPulse" withExtension:@"png"];
    return (url ? [[NSImage alloc] initWithContentsOfURL:url] : nil) ?:
        [NSImage imageWithSystemSymbolName:@"clipboard" accessibilityDescription:@"ClipPulse"];
}

static NSImage *CPMenuMark(void) {
    NSImage *image = [NSImage imageWithSize:NSMakeSize(17, 18) flipped:NO drawingHandler:^BOOL(NSRect rect) {
        (void)rect;
        [NSColor.blackColor set];
        NSBezierPath *board = [NSBezierPath bezierPathWithRoundedRect:NSMakeRect(2.5, 1.5, 12, 14) xRadius:3 yRadius:3];
        board.lineWidth = 1.45;
        [board stroke];
        [[NSBezierPath bezierPathWithRoundedRect:NSMakeRect(5.5, 14, 6, 3) xRadius:1.35 yRadius:1.35] fill];
        NSBezierPath *wave = [NSBezierPath bezierPath];
        [wave moveToPoint:NSMakePoint(4.5, 8.3)];
        [wave lineToPoint:NSMakePoint(6.6, 8.3)];
        [wave lineToPoint:NSMakePoint(7.9, 10.1)];
        [wave lineToPoint:NSMakePoint(9.4, 6.4)];
        [wave lineToPoint:NSMakePoint(10.7, 8.3)];
        [wave lineToPoint:NSMakePoint(12.4, 8.3)];
        wave.lineWidth = 1.2;
        wave.lineCapStyle = NSLineCapStyleRound;
        wave.lineJoinStyle = NSLineJoinStyleRound;
        [wave stroke];
        return YES;
    }];
    image.template = YES;
    return image;
}

static NSImageView *CPKindIcon(NSString *kind, NSString *detail) {
    NSString *symbol = @{@"url": @"link", @"code": @"chevron.left.forwardslash.chevron.right",
                         @"image": @"photo", @"file": @"doc", @"color": @"circle.fill"}[kind] ?: @"text.alignleft";
    NSImageView *icon = [NSImageView imageViewWithImage:[NSImage imageWithSystemSymbolName:symbol accessibilityDescription:nil]];
    icon.symbolConfiguration = [NSImageSymbolConfiguration configurationWithPointSize:13 weight:NSFontWeightMedium];
    icon.contentTintColor = CPAccent();
    unsigned hex = 0;
    if ([kind isEqual:@"color"] && [detail hasPrefix:@"#"] &&
        [[NSScanner scannerWithString:[detail substringFromIndex:1]] scanHexInt:&hex]) {
        icon.contentTintColor = [NSColor colorWithSRGBRed:((hex >> 16) & 255) / 255.0
            green:((hex >> 8) & 255) / 255.0 blue:(hex & 255) / 255.0 alpha:1];
    }
    return icon;
}

@interface CPController : NSObject <NSApplicationDelegate, NSWindowDelegate, NSTableViewDataSource, NSTableViewDelegate, NSSearchFieldDelegate>
@property NSStatusItem *status;
@property NSPanel *panel;
@property NSSearchField *search;
@property NSSegmentedControl *filters;
@property NSTableView *table;
@property NSTextField *hint;
@property NSImageView *thumbnail;
@property NSButton *fix;
@property NSTextField *capture;
@property NSTextField *doctorStatus;
@property NSTextField *countLabel;
@property NSScrollView *list;
@property NSStackView *empty;
@property NSTextField *emptyTitle;
@property NSTextField *emptyDetail;
@property NSArray<NSDictionary *> *rows;
@property NSRunningApplication *previous;
@property dispatch_queue_t watchQueue;
@property NSTimer *watchTimer;
@property NSTimer *verifyTimer;
@property id keyMonitor;
@property EventHotKeyRef hotKey;
@property EventHandlerRef hotHandler;
@property int64_t last;
@property BOOL watching;
@property BOOL busy;
@property BOOL hotKeyAvailable;
@property NSUInteger verifyTicks;
@property int64_t verifyCount;
@property BOOL unmarked;
@property BOOL verifyPolling;
@property NSUInteger refreshTicks;
@property BOOL paused;
@property NSInteger health;
@property NSString *watchError;
- (void)toggle:(id)sender;
@end

static OSStatus CPGlobalKey(EventHandlerCallRef next, EventRef event, void *data) {
    (void)next;
    EventHotKeyID hot;
    OSStatus status = GetEventParameter(event, kEventParamDirectObject, typeEventHotKeyID, NULL, sizeof(hot), NULL, &hot);
    if (status != noErr || hot.signature != 0x43504c53 || hot.id != 1) return eventNotHandledErr;
    CPController *controller = (__bridge CPController *)data;
    [controller toggle:nil];
    return noErr;
}

@implementation CPController

- (void)applicationDidFinishLaunching:(NSNotification *)note {
    (void)note;
    self.last = INT64_MIN;
    self.health = -1;
    self.watchQueue = dispatch_queue_create("com.clippulse.watch", DISPATCH_QUEUE_SERIAL);
    self.status = [NSStatusBar.systemStatusBar statusItemWithLength:NSVariableStatusItemLength];
    self.status.button.target = self;
    self.status.button.action = @selector(statusButtonPressed:);
    [self.status.button sendActionOn:NSEventMaskLeftMouseUp | NSEventMaskRightMouseUp];
    self.status.button.toolTip = @"ClipPulse";
    self.status.button.accessibilityLabel = @"ClipPulse";
    [self updateIcon];
    [self buildPanel];
    EventTypeSpec event = {kEventClassKeyboard, kEventHotKeyPressed};
    EventHandlerRef handler = NULL;
    EventHotKeyRef hotKey = NULL;
    if (InstallApplicationEventHandler(CPGlobalKey, 1, &event, (__bridge void *)self, &handler) == noErr) {
        self.hotHandler = handler;
        self.hotKeyAvailable = RegisterEventHotKey(kVK_ANSI_V, cmdKey | shiftKey, (EventHotKeyID){0x43504c53,1},
                                                    GetApplicationEventTarget(), 0, &hotKey) == noErr;
        self.hotKey = hotKey;
    }
    __weak CPController *weakSelf = self;
    self.keyMonitor = [NSEvent addLocalMonitorForEventsMatchingMask:NSEventMaskKeyDown handler:^NSEvent *(NSEvent *key) {
        CPController *strong = weakSelf;
        return [strong handleKey:key] ? nil : key;
    }];
    dispatch_async(self.watchQueue, ^{
        NSString *error = CPTake(cp_history_action(0, "maintain", ""));
        if (error) dispatch_async(dispatch_get_main_queue(), ^{ self.watchError = error; });
    });
    self.watchTimer = [NSTimer timerWithTimeInterval:0.3 target:self selector:@selector(tick:) userInfo:nil repeats:YES];
    [NSRunLoop.mainRunLoop addTimer:self.watchTimer forMode:NSRunLoopCommonModes];
    [self tick:nil];
}

- (void)applicationWillTerminate:(NSNotification *)note {
    (void)note;
    [self.watchTimer invalidate];
    [self.verifyTimer invalidate];
    if (self.keyMonitor) [NSEvent removeMonitor:self.keyMonitor];
    if (self.hotKey) UnregisterEventHotKey(self.hotKey);
    if (self.hotHandler) RemoveEventHandler(self.hotHandler);
}

- (void)updateIcon {
    NSString *symbol = self.paused ? @"pause.circle" : self.health > 1 ? @"exclamationmark.circle" : nil;
    NSImage *image = symbol ? [NSImage imageWithSystemSymbolName:symbol accessibilityDescription:@"ClipPulse"] : CPMenuMark();
    image.template = YES;
    self.status.button.image = image;
    self.status.button.title = image ? @"" : @"ClipPulse";
    self.status.button.toolTip = self.paused ? @"ClipPulse · capture paused" : @"ClipPulse";
    self.capture.stringValue = self.paused ? @"Capture paused" : @"Capture on";
    self.capture.textColor = self.paused ? NSColor.secondaryLabelColor : CPAccent();
    self.doctorStatus.stringValue = self.busy ? @"Running…" : self.health > 1 ? @"Needs attention" :
        self.health == 0 ? @"Checks passed" : @"Ready to check";
}

- (NSButton *)button:(NSString *)title action:(SEL)action {
    return [NSButton buttonWithTitle:title target:self action:action];
}

- (void)buildPanel {
    self.panel = [[NSPanel alloc] initWithContentRect:NSMakeRect(0, 0, 514, 550)
        styleMask:NSWindowStyleMaskTitled | NSWindowStyleMaskFullSizeContentView | NSWindowStyleMaskClosable | NSWindowStyleMaskUtilityWindow
        backing:NSBackingStoreBuffered defer:NO];
    self.panel.title = @"ClipPulse";
    self.panel.titleVisibility = NSWindowTitleHidden;
    self.panel.titlebarAppearsTransparent = YES;
    [self.panel standardWindowButton:NSWindowCloseButton].hidden = YES;
    self.panel.delegate = self;
    self.panel.floatingPanel = YES;
    self.panel.hidesOnDeactivate = YES;
    self.panel.releasedWhenClosed = NO;
    self.panel.collectionBehavior = NSWindowCollectionBehaviorMoveToActiveSpace | NSWindowCollectionBehaviorTransient;

    CPPanelSurface *body = [[CPPanelSurface alloc] initWithFrame:self.panel.contentView.bounds];
    self.panel.contentView = body;

    NSImageView *brand = [NSImageView imageViewWithImage:CPBrandImage()];
    brand.imageScaling = NSImageScaleProportionallyDown;
    [brand.widthAnchor constraintEqualToConstant:48].active = YES;
    [brand.heightAnchor constraintEqualToConstant:48].active = YES;
    NSTextField *title = CPLabel(@"ClipPulse", 23, NSFontWeightSemibold, NSColor.labelColor);
    NSButton *options = [self button:@"" action:@selector(showOptions:)];
    options.image = [NSImage imageWithSystemSymbolName:@"ellipsis.circle" accessibilityDescription:nil];
    options.imagePosition = NSImageOnly;
    options.bordered = NO;
    options.accessibilityLabel = @"ClipPulse options";
    options.toolTip = @"Settings and capture controls";
    [options.widthAnchor constraintEqualToConstant:28].active = YES;
    [options.heightAnchor constraintEqualToConstant:28].active = YES;
    self.capture = CPLabel(@"", 11, NSFontWeightMedium, NSColor.secondaryLabelColor);
    NSStackView *top = [NSStackView stackViewWithViews:@[brand, title, [NSView new], self.capture, options]];
    top.alignment = NSLayoutAttributeCenterY;
    top.spacing = 8;

    NSBox *doctorCard = [[NSBox alloc] initWithFrame:NSZeroRect];
    doctorCard.boxType = NSBoxCustom;
    doctorCard.borderType = NSLineBorder;
    doctorCard.borderWidth = 1;
    doctorCard.borderColor = NSColor.separatorColor;
    doctorCard.cornerRadius = 13;
    doctorCard.fillColor = [NSColor colorWithName:@"ClipPulseCard" dynamicProvider:^NSColor *(NSAppearance *appearance) {
        return CPDark(appearance) ? [NSColor colorWithWhite:1 alpha:0.065] : [NSColor colorWithWhite:1 alpha:0.62];
    }];
    doctorCard.contentViewMargins = NSMakeSize(0, 0);

    NSImageView *device = [NSImageView imageViewWithImage:
        [NSImage imageWithSystemSymbolName:@"iphone" accessibilityDescription:nil]];
    device.symbolConfiguration = [NSImageSymbolConfiguration configurationWithPointSize:16 weight:NSFontWeightMedium];
    device.contentTintColor = CPAccent();
    CPConstrainSize(device, 22, 24);
    NSTextField *doctorTitle = CPLabel(@"iPhone Clipboard", 13, NSFontWeightSemibold, NSColor.labelColor);
    self.doctorStatus = CPLabel(@"", 11, NSFontWeightMedium, NSColor.secondaryLabelColor);
    NSStackView *doctorHeader = [NSStackView stackViewWithViews:@[device, doctorTitle, [NSView new], self.doctorStatus]];
    doctorHeader.spacing = 6;
    doctorHeader.alignment = NSLayoutAttributeCenterY;

    self.fix = [[CPPrimaryButton alloc] initWithFrame:NSZeroRect];
    self.fix.title = @"Fix Handoff";
    self.fix.target = self;
    self.fix.action = @selector(fixPressed:);
    self.fix.bordered = NO;
    self.fix.accessibilityLabel = @"Fix iPhone Clipboard Handoff";
    NSButton *check = [self button:@"Check" action:@selector(checkPressed:)];
    NSButton *verify = [self button:@"Verify" action:@selector(verifyPressed:)];
    NSStackView *doctorActions = [NSStackView stackViewWithViews:@[[NSView new], check, verify, self.fix]];
    doctorActions.spacing = 6;
    doctorActions.alignment = NSLayoutAttributeCenterY;
    NSStackView *doctorLayout = [NSStackView stackViewWithViews:@[doctorHeader, doctorActions]];
    doctorLayout.orientation = NSUserInterfaceLayoutOrientationVertical;
    doctorLayout.alignment = NSLayoutAttributeLeading;
    doctorLayout.spacing = 9;
    doctorLayout.translatesAutoresizingMaskIntoConstraints = NO;
    NSView *cardContent = doctorCard.contentView;
    [cardContent addSubview:doctorLayout];
    [NSLayoutConstraint activateConstraints:@[
        [doctorLayout.leadingAnchor constraintEqualToAnchor:cardContent.leadingAnchor constant:13],
        [doctorLayout.trailingAnchor constraintEqualToAnchor:cardContent.trailingAnchor constant:-13],
        [doctorLayout.topAnchor constraintEqualToAnchor:cardContent.topAnchor constant:10],
        [doctorLayout.bottomAnchor constraintEqualToAnchor:cardContent.bottomAnchor constant:-10],
        [doctorHeader.widthAnchor constraintEqualToAnchor:doctorLayout.widthAnchor],
        [doctorActions.widthAnchor constraintEqualToAnchor:doctorLayout.widthAnchor],
    ]];

    NSTextField *historyTitle = CPLabel(@"History", 16, NSFontWeightSemibold, NSColor.labelColor);
    self.countLabel = CPLabel(@"", 11, NSFontWeightMedium, NSColor.secondaryLabelColor);
    NSStackView *historyHeader = [NSStackView stackViewWithViews:@[historyTitle, [NSView new], self.countLabel]];
    historyHeader.alignment = NSLayoutAttributeCenterY;
    self.search = [[NSSearchField alloc] initWithFrame:NSZeroRect];
    self.search.placeholderString = @"Search copied items";
    self.search.accessibilityLabel = @"Search clipboard history";
    self.search.delegate = self;
    self.search.sendsSearchStringImmediately = YES;
    self.search.target = self;
    self.search.action = @selector(refreshPressed:);

    self.filters = [NSSegmentedControl segmentedControlWithLabels:@[@"All", @"Pinned", @"From iPhone", @"Links", @"Images", @"Code"]
        trackingMode:NSSegmentSwitchTrackingSelectOne target:self action:@selector(refreshPressed:)];
    self.filters.segmentStyle = NSSegmentStyleRounded;
    self.filters.accessibilityLabel = @"History filter";
    self.filters.selectedSegment = 0;

    self.table = [[NSTableView alloc] initWithFrame:NSZeroRect];
    [self.table addTableColumn:[[NSTableColumn alloc] initWithIdentifier:@"item"]];
    self.table.headerView = nil;
    self.table.rowHeight = 46;
    self.table.intercellSpacing = NSMakeSize(0, 2);
    self.table.style = NSTableViewStyleInset;
    self.table.backgroundColor = NSColor.clearColor;
    self.table.accessibilityLabel = @"Clipboard items";
    self.table.delegate = self;
    self.table.dataSource = self;
    self.table.target = self;
    self.table.doubleAction = @selector(copySelected:);
    NSMenu *context = [[NSMenu alloc] initWithTitle:@"Item actions"];
    for (NSArray *pair in @[@[@"Copy", @"copy"], @[@"Copy as Plain Text", @"plain"], @[@"Pin / Unpin", @"toggle-pin"],
          @[@"Set Alias…", @"alias"], @[@"Delete", @"delete"], @[@"Format JSON and Copy", @"json"], @[@"Trim and Copy", @"trim"],
          @[@"URL Decode and Copy", @"url-decode"], @[@"Base64 Decode and Copy", @"base64"], @[@"Open Link", @"open-url"],
          @[@"Edit Before Paste…", @"edit"], @[@"Save Image to Desktop", @"save-image"]]) {
        NSMenuItem *item = [[NSMenuItem alloc] initWithTitle:pair[0] action:@selector(contextAction:) keyEquivalent:@""];
        item.target = self;
        item.representedObject = pair[1];
        [context addItem:item];
    }
    self.table.menu = context;
    NSScrollView *list = [[NSScrollView alloc] initWithFrame:NSZeroRect];
    list.documentView = self.table;
    list.hasVerticalScroller = YES;
    list.drawsBackground = NO;
    list.borderType = NSNoBorder;
    self.list = list;

    NSImageView *emptyIcon = [NSImageView imageViewWithImage:
        [NSImage imageWithSystemSymbolName:@"clipboard" accessibilityDescription:nil]];
    emptyIcon.symbolConfiguration = [NSImageSymbolConfiguration configurationWithPointSize:26 weight:NSFontWeightLight];
    emptyIcon.contentTintColor = CPAccent();
    CPConstrainSize(emptyIcon, 32, 32);
    self.emptyTitle = CPLabel(@"Your clipboard starts here", 14, NSFontWeightSemibold, NSColor.labelColor);
    self.emptyDetail = CPLabel(@"Copy something to see it in your history.", 12, NSFontWeightRegular, NSColor.secondaryLabelColor);
    self.empty = [NSStackView stackViewWithViews:@[emptyIcon, self.emptyTitle, self.emptyDetail]];
    self.empty.orientation = NSUserInterfaceLayoutOrientationVertical;
    self.empty.alignment = NSLayoutAttributeCenterX;
    self.empty.spacing = 6;

    NSView *history = [[NSView alloc] initWithFrame:NSZeroRect];
    list.translatesAutoresizingMaskIntoConstraints = NO;
    self.empty.translatesAutoresizingMaskIntoConstraints = NO;
    [history addSubview:list];
    [history addSubview:self.empty];
    [NSLayoutConstraint activateConstraints:@[
        [list.leadingAnchor constraintEqualToAnchor:history.leadingAnchor],
        [list.trailingAnchor constraintEqualToAnchor:history.trailingAnchor],
        [list.topAnchor constraintEqualToAnchor:history.topAnchor],
        [list.bottomAnchor constraintEqualToAnchor:history.bottomAnchor],
        [self.empty.centerXAnchor constraintEqualToAnchor:history.centerXAnchor],
        [self.empty.centerYAnchor constraintEqualToAnchor:history.centerYAnchor],
        [self.empty.widthAnchor constraintLessThanOrEqualToAnchor:history.widthAnchor constant:-10],
    ]];

    self.thumbnail = [[NSImageView alloc] initWithFrame:NSZeroRect];
    self.thumbnail.imageScaling = NSImageScaleProportionallyDown;
    self.thumbnail.accessibilityLabel = @"Selected image preview";
    self.thumbnail.hidden = YES;
    self.hint = CPLabel(@"", 11, NSFontWeightMedium, NSColor.secondaryLabelColor);
    NSBox *rule = [[NSBox alloc] initWithFrame:NSZeroRect];
    rule.boxType = NSBoxSeparator;
    NSStackView *layout = [NSStackView stackViewWithViews:@[top, doctorCard, historyHeader, self.search, self.filters, history, self.thumbnail, rule, self.hint]];
    layout.orientation = NSUserInterfaceLayoutOrientationVertical;
    layout.alignment = NSLayoutAttributeLeading;
    layout.spacing = 9;
    [layout setCustomSpacing:13 afterView:doctorCard];
    [layout setCustomSpacing:8 afterView:top];
    layout.translatesAutoresizingMaskIntoConstraints = NO;
    [body addSubview:layout];
    [NSLayoutConstraint activateConstraints:@[
        [layout.leadingAnchor constraintEqualToAnchor:body.leadingAnchor constant:17],
        [layout.trailingAnchor constraintEqualToAnchor:body.trailingAnchor constant:-17],
        [layout.topAnchor constraintEqualToAnchor:body.topAnchor constant:12],
        [layout.bottomAnchor constraintEqualToAnchor:body.bottomAnchor constant:-13],
        [history.heightAnchor constraintGreaterThanOrEqualToConstant:122],
        [self.thumbnail.heightAnchor constraintEqualToConstant:62],
        [self.thumbnail.widthAnchor constraintEqualToConstant:130],
    ]];
    for (NSView *row in @[top, doctorCard, historyHeader, self.search, history, rule, self.hint]) {
        [row.widthAnchor constraintEqualToAnchor:layout.widthAnchor].active = YES;
    }
    [self updateIcon];
}

- (void)tick:(id)sender {
    (void)sender;
    if (self.watching) return;
    self.watching = YES;
    int64_t last = self.last;
    BOOL timeForMaintenance = ++self.refreshTicks % 12000 == 0;
    BOOL visible = self.panel.visible;
    BOOL checkPause = self.refreshTicks % 7 == 1;
    BOOL wasPaused = self.paused;
    dispatch_async(self.watchQueue, ^{
        int64_t current = last;
        NSString *error = CPTake(cp_watch_tick(&current));
        if (timeForMaintenance) error = CPTake(cp_history_action(0, "maintain", "")) ?: error;
        BOOL paused = checkPause || current != last ? cp_pause_value() != 0 : wasPaused;
        dispatch_async(dispatch_get_main_queue(), ^{
            self.watching = NO;
            self.last = current;
            if (self.paused != paused) { self.paused = paused; [self updateIcon]; }
            self.watchError = error ?: (current != last ? nil : self.watchError);
            if (visible && self.panel.visible && (current != last || checkPause)) [self refresh];
        });
    });
}

- (void)statusButtonPressed:(NSStatusBarButton *)button {
    NSEvent *event = NSApp.currentEvent;
    BOOL secondary = event.type == NSEventTypeRightMouseUp ||
        (event.type == NSEventTypeLeftMouseUp && (event.modifierFlags & NSEventModifierFlagControl) != 0);
    if (!secondary) {
        [self toggle:button];
        return;
    }
    NSMenu *menu = [self statusContextMenu];
    NSRect bounds = button.bounds;
    NSPoint below = NSMakePoint(NSMinX(bounds), button.isFlipped ? NSMaxY(bounds) : NSMinY(bounds));
    [menu popUpMenuPositioningItem:nil atLocation:below inView:button];
}

- (NSMenu *)statusContextMenu {
    NSMenu *menu = [[NSMenu alloc] initWithTitle:@"ClipPulse"];
    NSMenuItem *history = [menu addItemWithTitle:@"Open History" action:@selector(showHistory:) keyEquivalent:@""];
    history.target = self;
    [menu addItem:NSMenuItem.separatorItem];
    NSMenuItem *quit = [menu addItemWithTitle:@"Quit ClipPulse" action:@selector(quit:) keyEquivalent:@"q"];
    quit.target = self;
    return menu;
}

- (void)toggle:(id)sender {
    if (self.panel.visible && self.panel.keyWindow) { [self.panel orderOut:nil]; return; }
    [self showHistory:sender];
}

- (void)showHistory:(id)sender {
    (void)sender;
    NSRunningApplication *front = NSWorkspace.sharedWorkspace.frontmostApplication;
    if (front && front.processIdentifier != NSProcessInfo.processInfo.processIdentifier) self.previous = front;
    NSWindow *statusWindow = self.status.button.window;
    if (statusWindow) {
        NSRect screen = statusWindow.screen.visibleFrame;
        NSRect rect = self.panel.frame;
        CGFloat x = NSMaxX(statusWindow.frame) - NSWidth(rect);
        [self.panel setFrameTopLeftPoint:NSMakePoint(MAX(NSMinX(screen), MIN(x, NSMaxX(screen) - NSWidth(rect))), MIN(NSMinY(statusWindow.frame), NSMaxY(screen)))];
    } else {
        [self.panel center];
    }
    [self refresh];
    [NSApp activateIgnoringOtherApps:YES];
    [self.panel makeKeyAndOrderFront:nil];
    [self.panel makeFirstResponder:self.search];
}

- (void)controlTextDidChange:(NSNotification *)note {
    if (note.object == self.search) [self refresh];
}

- (void)refreshPressed:(id)sender { (void)sender; [self refresh]; }

- (void)refresh {
    int64_t selected = [self selectedID];
    NSMutableArray *rows = [NSMutableArray array];
    NSArray *names = @[@"all", @"pinned", @"iphone", @"links", @"images", @"code"];
    NSInteger segment = MAX(0, self.filters.selectedSegment);
    NSString *error = CPTake(cp_history_list(self.search.stringValue.UTF8String, [names[segment] UTF8String],
                                          (__bridge void *)rows, CPAddRow));
    if (![rows isEqualToArray:self.rows]) {
        self.rows = rows;
        [self.table reloadData];
        if (rows.count) {
            NSUInteger index = [rows indexOfObjectPassingTest:^BOOL(NSDictionary *item, NSUInteger idx, BOOL *stop) {
                (void)idx; (void)stop; return [item[@"id"] longLongValue] == selected;
            }];
            [self.table selectRowIndexes:[NSIndexSet indexSetWithIndex:index == NSNotFound ? 0 : index] byExtendingSelection:NO];
        }
    }
    self.countLabel.stringValue = rows.count == 1 ? @"1 item" :
        [NSString stringWithFormat:@"%lu items", (unsigned long)rows.count];
    self.empty.hidden = rows.count != 0;
    self.list.hidden = rows.count == 0;
    BOOL filtered = self.search.stringValue.length || segment != 0;
    self.emptyTitle.stringValue = error ? @"History unavailable" : filtered ? @"No matches" : @"Your clipboard starts here";
    self.emptyDetail.stringValue = error ? @"Check the message below." : filtered ? @"Try a different search or filter." :
        self.paused ? @"Resume capture in the options menu." : @"Copy something to see it in your history.";
    if (!self.verifyTimer && !self.busy) {
        self.hint.stringValue = error ?: self.watchError ?: (
            self.hotKeyAvailable ? @"↵ Paste     ⇧↵ Plain text     ⌘P Pin     Esc Close" :
            @"↵ Paste     ⇧↵ Plain text     Global shortcut unavailable");
    }
}

- (NSInteger)numberOfRowsInTableView:(NSTableView *)tableView { (void)tableView; return self.rows.count; }

- (NSView *)tableView:(NSTableView *)view viewForTableColumn:(NSTableColumn *)col row:(NSInteger)row {
    (void)view; (void)col;
    NSDictionary *item = self.rows[row];
    NSString *kind = item[@"kind"];
    NSTextField *title = [NSTextField labelWithString:[item[@"alias"] length] ? item[@"alias"] : item[@"preview"]];
    title.lineBreakMode = NSLineBreakByTruncatingTail;
    title.font = [kind isEqual:@"code"] ? [NSFont monospacedSystemFontOfSize:13 weight:NSFontWeightRegular] : [NSFont systemFontOfSize:13];
    NSMutableArray *details = [NSMutableArray array];
    if ([item[@"pinned"] boolValue]) [details addObject:@"Pinned"];
    if ([item[@"remote"] boolValue]) [details addObject:@"From iPhone"];
    [details addObject:[kind isEqual:@"url"] ? @"Link" : kind.capitalizedString];
    if ([item[@"detail"] length]) [details addObject:item[@"detail"]];
    if ([item[@"source"] length] && ![item[@"remote"] boolValue]) [details addObject:item[@"source"]];
    NSTextField *subtitle = [NSTextField labelWithString:[details componentsJoinedByString:@" · "]];
    subtitle.lineBreakMode = NSLineBreakByTruncatingTail;
    subtitle.textColor = NSColor.secondaryLabelColor;
    subtitle.font = [NSFont systemFontOfSize:10];
    NSView *cell = [[NSView alloc] initWithFrame:NSZeroRect];
    NSImageView *icon = CPKindIcon(kind, item[@"detail"]);
    CPConstrainSize(icon, 22, 22);
    icon.translatesAutoresizingMaskIntoConstraints = NO;
    [cell addSubview:icon];
    NSStackView *labels = [NSStackView stackViewWithViews:@[title, subtitle]];
    labels.orientation = NSUserInterfaceLayoutOrientationVertical;
    labels.alignment = NSLayoutAttributeLeading;
    labels.spacing = 3;
    labels.translatesAutoresizingMaskIntoConstraints = NO;
    [cell addSubview:labels];
    [NSLayoutConstraint activateConstraints:@[
        [icon.leadingAnchor constraintEqualToAnchor:cell.leadingAnchor constant:8],
        [icon.centerYAnchor constraintEqualToAnchor:cell.centerYAnchor],
        [labels.leadingAnchor constraintEqualToAnchor:icon.trailingAnchor constant:8],
        [labels.trailingAnchor constraintEqualToAnchor:cell.trailingAnchor constant:-9],
        [labels.centerYAnchor constraintEqualToAnchor:cell.centerYAnchor],
        [title.widthAnchor constraintEqualToAnchor:labels.widthAnchor],
        [subtitle.widthAnchor constraintEqualToAnchor:labels.widthAnchor],
    ]];
    return cell;
}

- (void)tableViewSelectionDidChange:(NSNotification *)note {
    (void)note;
    NSInteger row = self.table.selectedRow;
    BOOL image = row >= 0 && row < (NSInteger)self.rows.count && [self.rows[row][@"kind"] isEqual:@"image"];
    self.thumbnail.hidden = !image;
    self.thumbnail.image = nil;
    if (image) {
        int64_t ident = [self selectedID];
        dispatch_async(self.watchQueue, ^{
            NSMutableData *data = [NSMutableData data];
            NSString *error = CPTake(cp_history_image(ident, (__bridge void *)data, CPImageBytes));
            NSImage *preview = error ? nil : [[NSImage alloc] initWithData:data];
            dispatch_async(dispatch_get_main_queue(), ^{
                if ([self selectedID] == ident) self.thumbnail.image = preview;
            });
        });
    }
}

- (int64_t)selectedID {
    NSInteger row = self.table.selectedRow;
    return row >= 0 && row < (NSInteger)self.rows.count ? [self.rows[row][@"id"] longLongValue] : 0;
}

- (BOOL)handleKey:(NSEvent *)event {
    if (event.window != self.panel || !self.panel.keyWindow) return NO;
    NSUInteger flags = event.modifierFlags & NSEventModifierFlagDeviceIndependentFlagsMask;
    BOOL command = (flags & NSEventModifierFlagCommand) != 0;
    BOOL shift = (flags & NSEventModifierFlagShift) != 0;
    unsigned short key = event.keyCode;
    if (key == kVK_Escape) { [self.panel orderOut:nil]; return YES; }
    if (key == kVK_Tab && !command) {
        NSInteger count = self.filters.segmentCount;
        self.filters.selectedSegment = (self.filters.selectedSegment + (shift ? count - 1 : 1)) % count;
        [self refresh];
        return YES;
    }
    if (key == kVK_UpArrow || key == kVK_DownArrow) {
        if (self.rows.count) {
            NSInteger index = MAX(0, MIN((NSInteger)self.rows.count - 1, self.table.selectedRow + (key == kVK_UpArrow ? -1 : 1)));
            [self.table selectRowIndexes:[NSIndexSet indexSetWithIndex:index] byExtendingSelection:NO];
            [self.table scrollRowToVisible:index];
        }
        return YES;
    }
    if (key == kVK_Return || key == kVK_ANSI_KeypadEnter) {
        [self perform:shift ? @"plain" : @"copy" ident:[self selectedID] argument:@"" paste:YES];
        return YES;
    }
    if (command && (key == kVK_ANSI_P || key == kVK_Delete)) {
        [self perform:key == kVK_ANSI_P ? @"toggle-pin" : @"delete" ident:[self selectedID] argument:@"" paste:NO];
        return YES;
    }
    if (command) {
        NSString *ch = event.charactersIgnoringModifiers;
        if (ch.length == 1 && [ch characterAtIndex:0] >= '1' && [ch characterAtIndex:0] <= '9') {
            NSUInteger index = [ch characterAtIndex:0] - '1';
            if (index < self.rows.count) [self perform:@"copy" ident:[self.rows[index][@"id"] longLongValue] argument:@"" paste:YES];
            return YES;
        }
    }
    if (!command && event.characters.length && self.panel.firstResponder == self.table) {
        [self.panel makeFirstResponder:self.search];
        [self.panel.firstResponder keyDown:event];
        return YES;
    }
    return NO;
}

- (void)copySelected:(id)sender {
    (void)sender;
    [self perform:@"copy" ident:[self selectedID] argument:@"" paste:YES];
}

- (void)contextAction:(NSMenuItem *)sender {
    NSInteger row = self.table.clickedRow;
    int64_t ident = row >= 0 && row < (NSInteger)self.rows.count ? [self.rows[row][@"id"] longLongValue] : [self selectedID];
    NSString *name = sender.representedObject;
    if (!ident) return;
    NSString *argument = @"";
    if ([name isEqual:@"edit"] || [name isEqual:@"alias"]) {
        BOOL editing = [name isEqual:@"edit"];
        NSString *initial = editing ? CPTake(cp_history_text(ident)) : @"";
        if (editing && !initial.length) { self.hint.stringValue = @"Select a text item to edit."; return; }
        NSAlert *alert = [NSAlert new];
        alert.messageText = editing ? @"Edit Before Paste" : @"Set Snippet Alias";
        [alert addButtonWithTitle:editing ? @"Copy and Paste" : @"Save"];
        [alert addButtonWithTitle:@"Cancel"];
        NSScrollView *inputScroll = [[NSScrollView alloc] initWithFrame:NSMakeRect(0, 0, 360, editing ? 125 : 42)];
        NSTextView *input = [[NSTextView alloc] initWithFrame:inputScroll.bounds];
        input.string = initial ?: @"";
        inputScroll.documentView = input;
        inputScroll.hasVerticalScroller = YES;
        input.font = [NSFont systemFontOfSize:13];
        alert.accessoryView = inputScroll;
        [alert.window setInitialFirstResponder:input];
        if ([alert runModal] != NSAlertFirstButtonReturn) return;
        argument = input.string;
    }
    [self perform:name ident:ident argument:argument paste:[name isEqual:@"edit"]];
}

- (void)perform:(NSString *)name ident:(int64_t)ident argument:(NSString *)argument paste:(BOOL)paste {
    if (!ident) return;
    NSString *error = CPTake(cp_history_action(ident, name.UTF8String, argument.UTF8String));
    if (error) { self.hint.stringValue = error; NSBeep(); return; }
    if (paste) {
        NSRunningApplication *app = self.previous;
        if (app && !app.terminated && AXIsProcessTrusted()) {
            [self.panel orderOut:nil];
            [app activateWithOptions:0];
            dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 140 * NSEC_PER_MSEC), dispatch_get_main_queue(), ^{
                if (NSWorkspace.sharedWorkspace.frontmostApplication.processIdentifier != app.processIdentifier) return;
                CGEventRef down = CGEventCreateKeyboardEvent(NULL, kVK_ANSI_V, true);
                CGEventRef up = CGEventCreateKeyboardEvent(NULL, kVK_ANSI_V, false);
                if (down && up) {
                    CGEventSetFlags(down, kCGEventFlagMaskCommand);
                    CGEventSetFlags(up, kCGEventFlagMaskCommand);
                    CGEventPostToPid(app.processIdentifier, down);
                    CGEventPostToPid(app.processIdentifier, up);
                }
                if (down) CFRelease(down);
                if (up) CFRelease(up);
            });
        } else {
            [self.panel orderOut:nil];
            [app activateWithOptions:0];
        }
    } else {
        [self refresh];
        if ([name isEqual:@"copy"] || [name isEqual:@"plain"] || [@[@"json",@"trim",@"url-decode",@"base64"] containsObject:name])
            self.hint.stringValue = @"Copied — press ⌘V in your app.";
        if ([name isEqual:@"save-image"]) self.hint.stringValue = @"Image saved to Desktop.";
    }
}

- (void)fixPressed:(id)sender { (void)sender; [self doctor:YES deep:NO]; }
- (void)checkPressed:(id)sender { (void)sender; [self doctor:NO deep:NO]; }
- (void)deepPressed:(id)sender {
    (void)sender;
    NSAlert *alert = [NSAlert new];
    alert.messageText = @"Deep repair";
    alert.informativeText = @"macOS will ask for an administrator password. Repair briefly interrupts Bluetooth and Wi-Fi.";
    [alert addButtonWithTitle:@"Continue"];
    [alert addButtonWithTitle:@"Cancel"];
    if ([alert runModal] == NSAlertFirstButtonReturn) [self doctor:YES deep:YES];
}

- (void)doctor:(BOOL)fix deep:(BOOL)deep {
    if (self.busy || self.verifyTimer) return;
    self.busy = YES;
    self.fix.enabled = NO;
    [self updateIcon];
    self.hint.stringValue = fix ? @"Repairing Handoff…" : @"Checking Handoff…";
    dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED, 0), ^{
        NSString *report = CPTake(cp_doctor(fix, deep));
        dispatch_async(dispatch_get_main_queue(), ^{
            self.busy = NO;
            self.fix.enabled = YES;
            if (fix) {
                self.health = [report containsString:@"0 checks still need attention."] &&
                    ![report containsString:@"Could not"] && ![report containsString:@"unconfirmed"] ? 0 : 2;
            } else {
                self.health = [report containsString:@"FAIL"] || [report containsString:@"WARN"] ? 2 : 0;
            }
            [self updateIcon];
            [self showReport:report ?: @"" fixed:fix];
        });
    });
}

- (void)showReport:(NSString *)report fixed:(BOOL)fixed {
    NSAlert *alert = [NSAlert new];
    alert.messageText = fixed ? @"Handoff Repair" : @"Handoff Diagnostics";
    if (fixed) [alert addButtonWithTitle:@"Verify with iPhone"];
    [alert addButtonWithTitle:@"Done"];
    NSScrollView *scroll = [[NSScrollView alloc] initWithFrame:NSMakeRect(0, 0, 610, 285)];
    scroll.hasVerticalScroller = YES;
    NSTextView *text = [[NSTextView alloc] initWithFrame:scroll.bounds];
    text.editable = NO;
    text.font = [NSFont monospacedSystemFontOfSize:11 weight:NSFontWeightRegular];
    text.string = report;
    scroll.documentView = text;
    alert.accessoryView = scroll;
    NSModalResponse response = [alert runModal];
    [self refresh];
    if (fixed && response == NSAlertFirstButtonReturn) [self verifyPressed:nil];
}

- (void)verifyPressed:(id)sender {
    (void)sender;
    if (self.verifyTimer || self.busy) return;
    self.verifyTicks = 0;
    self.verifyCount = INT64_MIN;
    self.unmarked = NO;
    self.hint.stringValue = @"Copy a harmless word on your iPhone now (15 seconds)…";
    self.verifyTimer = [NSTimer timerWithTimeInterval:0.2 target:self selector:@selector(verifyTick:) userInfo:nil repeats:YES];
    [NSRunLoop.mainRunLoop addTimer:self.verifyTimer forMode:NSRunLoopCommonModes];
    [self verifyTick:nil];
}

- (void)verifyTick:(id)sender {
    (void)sender;
    if (self.verifyTicks++ >= 75) {
        [self endVerify:self.unmarked ? @"Clipboard changed without a remote marker. Try pasting in Notes." : @"No Universal Clipboard item detected."];
        return;
    }
    if (self.verifyPolling) return;
    self.verifyPolling = YES;
    int64_t previous = self.verifyCount;
    dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED, 0), ^{
        int64_t count = cp_verify_count();
        int result = previous != INT64_MIN && previous != count ? cp_snapshot(count, true, NULL, NULL, NULL) : 0;
        dispatch_async(dispatch_get_main_queue(), ^{
            self.verifyPolling = NO;
            if (!self.verifyTimer) return;
            self.verifyCount = count;
            if (result == 2) [self endVerify:@"Universal Clipboard received. Remote marker confirmed."];
            if (result == 1) self.unmarked = YES;
        });
    });
}

- (void)endVerify:(NSString *)result {
    [self.verifyTimer invalidate];
    self.verifyTimer = nil;
    NSAlert *alert = [NSAlert new];
    alert.messageText = @"Continuity Verification";
    alert.informativeText = result;
    [alert runModal];
    [self refresh];
}

- (NSURL *)loginFile {
    NSURL *home = [NSURL fileURLWithPath:NSHomeDirectory() isDirectory:YES];
    return [home URLByAppendingPathComponent:@"Library/LaunchAgents/com.clippulse.agent.plist"];
}

- (void)loginToggle:(id)sender {
    (void)sender;
    NSURL *file = [self loginFile];
    NSFileManager *fm = NSFileManager.defaultManager;
    NSError *error = nil;
    if ([fm fileExistsAtPath:file.path]) {
        NSDictionary *existing = [NSDictionary dictionaryWithContentsOfURL:file];
        if (![existing[@"Label"] isEqual:@"com.clippulse.agent"] || ![existing[@"ProgramArguments"] isKindOfClass:NSArray.class] ||
            ![[existing[@"ProgramArguments"] lastObject] isEqual:@"daemon"]) {
            self.hint.stringValue = @"Another launch agent uses the ClipPulse name.";
            return;
        }
        if ([fm removeItemAtURL:file error:&error]) self.hint.stringValue = @"Launch at login disabled.";
    } else {
        NSString *path = NSBundle.mainBundle.executablePath;
        NSDictionary *agent = @{@"Label": @"com.clippulse.agent", @"ProgramArguments": @[path, @"daemon"],
                                 @"RunAtLoad": @YES, @"LimitLoadToSessionType": @"Aqua"};
        if ([fm createDirectoryAtURL:file.URLByDeletingLastPathComponent withIntermediateDirectories:YES attributes:nil error:&error]) {
            NSData *data = [NSPropertyListSerialization dataWithPropertyList:agent format:NSPropertyListXMLFormat_v1_0 options:0 error:&error];
            if ([data writeToURL:file options:NSDataWritingAtomic error:&error]) self.hint.stringValue = @"ClipPulse will launch at your next login.";
        }
    }
    if (error) self.hint.stringValue = error.localizedDescription;
}

- (void)pauseMenu:(NSMenuItem *)sender {
    NSString *mode = sender.representedObject;
    NSString *error = CPTake(cp_history_action(0, "pause", mode.UTF8String));
    self.paused = cp_pause_value() != 0;
    [self updateIcon];
    [self refresh];
    if (error) self.hint.stringValue = error;
}

- (void)alwaysPlain:(id)sender {
    (void)sender;
    NSString *error = CPTake(cp_history_action(0, "always-plain", ""));
    self.hint.stringValue = error ?: @"Always Plain Text preference toggled.";
}

- (void)accessibility:(id)sender {
    (void)sender;
    NSDictionary *options = @{(__bridge NSString *)kAXTrustedCheckOptionPrompt: @YES};
    BOOL trusted = AXIsProcessTrustedWithOptions((__bridge CFDictionaryRef)options);
    self.hint.stringValue = trusted ? @"Auto-paste is enabled." : @"Allow ClipPulse in System Settings → Accessibility.";
}

- (void)showOptions:(NSButton *)sender {
    NSMenu *menu = [[NSMenu alloc] initWithTitle:@"ClipPulse"];
    NSString *login = [NSFileManager.defaultManager fileExistsAtPath:[self loginFile].path] ? @"Disable Launch at Login" : @"Launch at Login";
    for (NSArray *entry in @[
        @[@"Pause 15 Minutes", NSStringFromSelector(@selector(pauseMenu:)), @"15"],
        @[@"Pause Until Resumed", NSStringFromSelector(@selector(pauseMenu:)), @"until-resumed"],
        @[@"Resume Capture", NSStringFromSelector(@selector(pauseMenu:)), @"resume"],
        @[@"Toggle Always Plain Text", NSStringFromSelector(@selector(alwaysPlain:)), @""],
        @[login, NSStringFromSelector(@selector(loginToggle:)), @""],
        @[@"Enable Auto-Paste…", NSStringFromSelector(@selector(accessibility:)), @""],
        @[@"Deep Fix (Admin)…", NSStringFromSelector(@selector(deepPressed:)), @""],
        @[@"Quit ClipPulse", NSStringFromSelector(@selector(quit:)), @""],
    ]) {
        NSMenuItem *item = [[NSMenuItem alloc] initWithTitle:entry[0] action:NSSelectorFromString(entry[1]) keyEquivalent:@""];
        item.target = self;
        item.representedObject = entry[2];
        [menu addItem:item];
    }
    [menu popUpMenuPositioningItem:nil atLocation:NSMakePoint(0, 0) inView:sender];
}

- (void)quit:(id)sender { (void)sender; [NSApp terminate:nil]; }

@end

int cp_ui_run(void) {
    @autoreleasepool {
        NSApplication *app = NSApplication.sharedApplication;
        [app setActivationPolicy:NSApplicationActivationPolicyAccessory];
        __attribute__((objc_precise_lifetime)) CPController *controller = [CPController new];
        app.delegate = controller;
        [app run];
        return 0;
    }
}
