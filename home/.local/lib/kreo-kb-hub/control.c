#define WIN32_LEAN_AND_MEAN
#include <windows.h>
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

static BOOL tune(HWND root, int gain, int smoothness)
{
    HWND music = control(root, "Button", 7, 284, 51, 51, 0);
    if (!button(music)) return FALSE;
    if (!control(root, "SysTreeView32", 66, 100, 218, 620, 2433)) return FALSE;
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

static BOOL close_to_tray(HWND root)
{
    HWND global = control(root, "Button", 7, 110, 51, 51, 0);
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
    BOOL tray = argc == 2 && !strcmp(argv[1], "tray");
    long gain = argc == 3 ? number(argv[1]) : -1;
    long smoothness = argc == 3 ? number(argv[2]) : -1;
    if (!tray && (gain < 5 || gain > 20 || smoothness < 1 || smoothness > 12)) {
        fputs("Enter gain from 0.5 to 2.0 (in tenths) and smoothness from 1 to 12.\n", stderr);
        return 2;
    }
    for (int attempt = 0; attempt < (tray ? 50 : 1); ++attempt) {
        HWND hub = FindWindowA("#32770", "Kreo KB Hub");
        if (hub) {
            if (!tray && tune(hub, (int)gain, (int)smoothness)) return 0;
            if (tray && close_to_tray(hub)) return 0;
        }
        if (tray) Sleep(200);
    }
    fputs("Kreo KB Hub controls are unavailable. Check that the Hub and Swarm 75 are connected.\n", stderr);
    return 1;
}
