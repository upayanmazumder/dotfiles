#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <commctrl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* Kreo KB Hub 2.0.0 uses owner-drawn controls without automation IDs.
 * Match the control class and its position in the 1200x720 skin.
 * Send messages inside Wine without moving focus or the pointer. */
struct control {
    HWND root, found;
    const char *class;
    int x, y, width, height, id;
};

static BOOL CALLBACK find_control(HWND hwnd, LPARAM data)
{
    struct control *c = (struct control *)data;
    for (HWND w = hwnd; w != c->root; w = GetParent(w)) {
        if (!w || !(GetWindowLongPtrA(w, GWL_STYLE) & WS_VISIBLE))
            return TRUE;
    }
    char class[32];
    RECT rect, root;
    GetClassNameA(hwnd, class, sizeof class);
    if (strcmp(class, c->class) || (c->id && GetDlgCtrlID(hwnd) != c->id))
        return TRUE;
    GetWindowRect(hwnd, &rect);
    GetClientRect(c->root, &root);
    MapWindowPoints(NULL, c->root, (POINT *)&rect, 2);
    int dimensions[] = {rect.left, rect.top, rect.right - rect.left, rect.bottom - rect.top};
    int expected[] = {c->x, c->y, c->width, c->height};
    for (unsigned i = 0; i < sizeof dimensions / sizeof *dimensions; ++i)
        if (abs(dimensions[i] - MulDiv(expected[i], root.right, 1200)) > 2)
            return TRUE;
    c->found = hwnd;
    return FALSE;
}

static HWND control(HWND root, const char *class, int x, int y, int width, int height, int id)
{
    struct control c = {root, NULL, class, x, y, width, height, id};
    EnumChildWindows(root, find_control, (LPARAM)&c);
    return c.found;
}

static BOOL send(HWND hwnd, UINT message, WPARAM wparam, LPARAM lparam, DWORD_PTR *result)
{
    DWORD_PTR ignored;
    return hwnd && SendMessageTimeoutA(hwnd, message, wparam, lparam,
        SMTO_ABORTIFHUNG | SMTO_BLOCK, 1000, result ? result : &ignored);
}

static BOOL button(HWND hwnd)
{
    return hwnd && send(GetParent(hwnd), WM_COMMAND,
        MAKEWPARAM(GetDlgCtrlID(hwnd), BN_CLICKED), (LPARAM)hwnd, NULL);
}

static BOOL click(HWND hwnd, int x, int y)
{
    LPARAM pos = MAKELPARAM(x, y);
    return send(hwnd, WM_MOUSEMOVE, 0, pos, NULL) &&
        send(hwnd, WM_LBUTTONDOWN, MK_LBUTTON, pos, NULL) &&
        send(hwnd, WM_LBUTTONUP, 0, pos, NULL);
}

static BOOL slider(HWND hwnd, int step, int last)
{
    RECT rect;
    if (!hwnd || !GetClientRect(hwnd, &rect)) return FALSE;
    int inset = rect.bottom / 2;
    return click(hwnd, inset + MulDiv(rect.right - 2 * inset, step, last), inset);
}

static int section_y(const char *section)
{
    if (!strcmp(section, "device")) return 110;
    if (!strcmp(section, "keys")) return 168;
    if (!strcmp(section, "lighting")) return 226;
    if (!strcmp(section, "audio")) return 284;
    if (!strcmp(section, "macros")) return 342;
    return 0;
}

static BOOL navigate(HWND root, int y)
{
    return button(control(root, "Button", 7, y, 51, 51, 0));
}

struct tree_search {
    HWND root, found;
    DWORD_PTR count;
    BOOL visible;
};

static BOOL CALLBACK find_tree(HWND hwnd, LPARAM data)
{
    struct tree_search *t = (struct tree_search *)data;
    char class[32];
    DWORD_PTR count = 0;
    GetClassNameA(hwnd, class, sizeof class);
    if (strcmp(class, WC_TREEVIEWA) || GetDlgCtrlID(hwnd) != 2433) return TRUE;
    if (t->visible)
        for (HWND w = hwnd; w != t->root; w = GetParent(w))
            if (!w || !(GetWindowLongPtrA(w, GWL_STYLE) & WS_VISIBLE)) return TRUE;
    if (!send(hwnd, TVM_GETCOUNT, 0, 0, &count) || count != t->count) return TRUE;
    t->found = hwnd;
    return FALSE;
}

/* The effect trees have 10 (music) or 17 (keyboard) items. */
static HWND effect_tree(HWND root, DWORD_PTR count, BOOL visible)
{
    struct tree_search t = {root, NULL, count, visible};
    EnumChildWindows(root, find_tree, (LPARAM)&t);
    return t.found;
}

/* Opening a page again makes the Hub reselect its own effect. Open a page
 * only when it is not already showing. */
static BOOL ensure_page(HWND root, int y, DWORD_PTR count)
{
    return effect_tree(root, count, TRUE) || navigate(root, y);
}

/* Index of the selected effect, or -1 when the Hub has not filled the tree. */
static int selected_effect(HWND root, DWORD_PTR count)
{
    HWND tree = effect_tree(root, count, FALSE);
    DWORD_PTR item, selected;
    if (!tree || !send(tree, TVM_GETNEXTITEM, TVGN_CARET, 0, &selected) || !selected ||
        !send(tree, TVM_GETNEXTITEM, TVGN_ROOT, 0, &item))
        return -1;
    for (int i = 0; item && i < (int)count; ++i) {
        if (item == selected) return i;
        if (!send(tree, TVM_GETNEXTITEM, TVGN_NEXT, item, &item)) return -1;
    }
    return -1;
}

static BOOL select_preset(HWND root, int y, int index, DWORD_PTR expected_count)
{
    if (!ensure_page(root, y, expected_count)) return FALSE;
    HWND tree = NULL;
    DWORD_PTR count = 0, item, selected;
    /* The Hub can populate its effect tree after the navigation message returns. */
    for (int attempt = 0; attempt < 20; ++attempt) {
        tree = control(root, WC_TREEVIEWA, 66, 100, 218, 620, 2433);
        if (tree && send(tree, TVM_GETCOUNT, 0, 0, &count) && count) break;
        Sleep(50);
    }
    if (count != expected_count) return FALSE;
    if (!send(tree, TVM_GETNEXTITEM, TVGN_ROOT, 0, &item)) return FALSE;
    for (int i = 0; i < index; ++i)
        if (!item || !send(tree, TVM_GETNEXTITEM, TVGN_NEXT, item, &item))
            return FALSE;
    if (!item || !send(tree, TVM_SELECTITEM, TVGN_CARET, item, NULL) ||
        !send(tree, TVM_GETNEXTITEM, TVGN_CARET, 0, &selected) || selected != item)
        return FALSE;
    /* The Light effect page only previews a selection. Its save button
     * sends the effect to the keyboard. The music page applies at once. */
    if (expected_count != 17) return TRUE;
    HWND save = NULL;
    for (int attempt = 0; !save && attempt < 20; ++attempt) {
        save = control(root, "Button", 1126, 501, 19, 19, 0);
        if (!save) Sleep(50);
    }
    /* The save writes to the keyboard before it returns. Over 2.4 GHz this
     * takes longer than the usual one second message timeout. */
    DWORD_PTR ignored;
    return save && SendMessageTimeoutA(GetParent(save), WM_COMMAND,
        MAKEWPARAM(GetDlgCtrlID(save), BN_CLICKED), (LPARAM)save,
        SMTO_ABORTIFHUNG | SMTO_BLOCK, 8000, &ignored);
}

static BOOL toggle_audio(HWND root)
{
    if (!ensure_page(root, section_y("audio"), 10)) return FALSE;
    HWND toggle = control(root, "Button", 718, 483, 45, 18, 0);
    RECT rect;
    return toggle && GetClientRect(toggle, &rect) &&
        click(toggle, rect.right / 2, rect.bottom / 2);
}

static BOOL tune(HWND root, int gain, int smoothness)
{
    if (!ensure_page(root, section_y("audio"), 10)) return FALSE;
    if (!control(root, WC_TREEVIEWA, 66, 100, 218, 620, 2433)) return FALSE;
    HWND gain_control = control(root, "AfxWnd90su", 376, 665, 220, 12, 104);
    if (!gain_control) {
        HWND advanced = control(root, "Button", 336, 632, 14, 14, 0);
        RECT rect;
        if (!advanced || !GetClientRect(advanced, &rect) ||
            !click(advanced, rect.right / 2, rect.bottom / 2))
            return FALSE;
        gain_control = control(root, "AfxWnd90su", 376, 665, 220, 12, 104);
    }
    HWND smooth_control = control(root, "AfxWnd90su", 376, 693, 220, 12, 104);
    return gain_control && smooth_control && slider(gain_control, gain - 5, 15) &&
        slider(smooth_control, smoothness - 1, 11);
}

/* The Hub shows only a full-window "connect your device" page until it finds
 * the keyboard. The navigation bar exists only when a keyboard is connected. */
static HWND global_button(HWND root)
{
    return control(root, "Button", 7, 110, 51, 51, 0);
}

static BOOL close_to_tray(HWND root)
{
    HWND global = global_button(root);
    if (!global) return FALSE;
    if (!IsWindowVisible(root)) return TRUE;
    if (!button(global) ||
        !button(control(root, "Button", 66, 197, 220, 28, 0)))
        return FALSE;
    HWND radio = NULL;
    for (int attempt = 0; !radio && attempt < 10; ++attempt) {
        radio = control(root, "Button", 313, 209, 16, 16, 0);
        if (!radio) Sleep(50);
    }
    RECT rect;
    return radio && GetClientRect(radio, &rect) &&
        click(radio, rect.right / 2, rect.bottom / 2) &&
        button(control(root, "Button", 1153, 15, 19, 19, 0)) &&
        IsWindow(root) && !IsWindowVisible(root);
}

static long number(const char *text)
{
    char *end;
    long value = strtol(text, &end, 10);
    return end == text || *end ? -1 : value;
}

int main(int argc, char **argv)
{
    const char *command = argc > 1 ? argv[1] : "";
    BOOL tray = argc == 2 && !strcmp(command, "tray");
    BOOL toggle = argc == 2 && !strcmp(command, "toggle-audio");
    BOOL status = argc == 2 && !strcmp(command, "status");
    BOOL show = argc == 2 && !strcmp(command, "show");
    BOOL wait_device = argc == 2 && !strcmp(command, "wait-device");
    BOOL read = argc == 2 && !strcmp(command, "read");
    int section = argc >= 3 ? section_y(argv[2]) : 0;
    BOOL open = argc == 3 && !strcmp(command, "open") && section;
    int count = section == 284 ? 10 : section == 226 ? 17 : 0;
    long index = argc == 4 ? number(argv[3]) : -1;
    BOOL preset = !strcmp(command, "preset") && index >= 0 && index < count;
    long gain = argc == 4 ? number(argv[2]) : -1;
    long smoothness = argc == 4 ? number(argv[3]) : -1;
    BOOL tuning = !strcmp(command, "tune") &&
        gain >= 5 && gain <= 20 && smoothness >= 1 && smoothness <= 12;
    if (!tray && !toggle && !open && !preset && !tuning && !status && !show && !wait_device && !read) {
        fputs("Invalid Kreo command or setting.\n", stderr);
        return 2;
    }
    if (wait_device) {
        /* Exit 0 when the keyboard connects, 1 when the Hub closes. */
        HWND hub;
        while ((hub = FindWindowA("#32770", "Kreo KB Hub"))) {
            if (global_button(hub)) return 0;
            Sleep(1000);
        }
        return 1;
    }
    BOOL no_device = FALSE;
    int hidden_for = -1;
    for (int attempt = 0; attempt < (tray || show ? 50 : 1); ++attempt) {
        HWND hub = FindWindowA("#32770", "Kreo KB Hub");
        if (hub) {
            if (status) {
                puts(global_button(hub) ? "ready" : "disconnected");
                return 0;
            }
            if (read) {
                /* The Hub keeps the selected effects when it is hidden. */
                if (!global_button(hub)) return 3;
                printf("%d %d\n", selected_effect(hub, 10), selected_effect(hub, 17));
                return 0;
            }
            if (show) {
                ShowWindow(hub, SW_RESTORE);
                SetForegroundWindow(hub);
                if (IsWindowVisible(hub)) return 0;
            }
            /* Without a keyboard the Hub can only ask for one. The Hub shows that
             * page after it starts, so hide it when it appears and confirm it
             * stays hidden for one second. The service applies the saved mode
             * when the keyboard connects. */
            if (tray && !global_button(hub)) {
                no_device = TRUE;
                if (IsWindowVisible(hub)) {
                    ShowWindow(hub, SW_HIDE);
                    hidden_for = 0;
                } else if (hidden_for >= 0 && ++hidden_for >= 5) {
                    return 3;
                }
            }
            if (tuning && tune(hub, (int)gain, (int)smoothness)) return 0;
            if (preset && select_preset(hub, section, (int)index, count)) return 0;
            if (toggle && toggle_audio(hub)) return 0;
            if (open && navigate(hub, section)) {
                ShowWindow(hub, SW_RESTORE);
                SetForegroundWindow(hub);
                if (IsWindowVisible(hub)) return 0;
            }
            if (tray && close_to_tray(hub)) return 0;
        }
        if (tray || show) Sleep(200);
    }
    if (show || status || read) {
        fputs("Kreo KB Hub is not running.\n", stderr);
        return 1;
    }
    if (tray && no_device) return 3;
    fputs("Kreo KB Hub controls are unavailable. Check that the Hub and Swarm 75 are connected.\n", stderr);
    return 1;
}
