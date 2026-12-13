#ifndef UNICODE
#define UNICODE 1
#endif
#define _UNICODE
#define _WIN32_WINNT 0x0601
#include <windows.h>
#include <winhttp.h>
#include <wincrypt.h>
#include <commctrl.h>
#include <shellapi.h>
#include <objbase.h>
#include <strsafe.h>
#include <stdint.h>
#include "setup-payloads.h"

enum { progress_msg = WM_APP + 1, done_msg, setup_installed = 17 };
typedef struct { const Payload *file; const wchar_t *test_dir; HWND window; HANDLE cancelled; } Download;
static HWND bar;
static const wchar_t *caption = L"Aardvarkland: Anthill Setup";

static const Payload *select_payload(WORD cpu, DWORD major, DWORD minor, WORD sp) {
    if (major < 6 || (major == 6 && (minor == 0 || (minor == 1 && sp == 0)))) return NULL;
    if (cpu == PROCESSOR_ARCHITECTURE_ARM64) return major >= 10 ? &payload_arm64 : NULL;
    if (cpu == PROCESSOR_ARCHITECTURE_AMD64) return major >= 10 ? &payload_x64 : &payload_win7_x64;
    if (cpu == PROCESSOR_ARCHITECTURE_INTEL) return major >= 10 ? &payload_x86 : &payload_win7_x86;
    return NULL;
}

static const Payload *native_payload(void) {
    SYSTEM_INFO info;
    GetNativeSystemInfo(&info);
    WORD cpu = info.wProcessorArchitecture;
    typedef BOOL (WINAPI *Wow2)(HANDLE, USHORT *, USHORT *);
    Wow2 wow2 = (Wow2)GetProcAddress(GetModuleHandleW(L"kernel32.dll"), "IsWow64Process2");
    USHORT machine, native;
    if (wow2 && wow2(GetCurrentProcess(), &machine, &native)) {
        switch (native) {
        case IMAGE_FILE_MACHINE_ARM64: cpu = PROCESSOR_ARCHITECTURE_ARM64; break;
        case IMAGE_FILE_MACHINE_AMD64: cpu = PROCESSOR_ARCHITECTURE_AMD64; break;
        case IMAGE_FILE_MACHINE_I386: cpu = PROCESSOR_ARCHITECTURE_INTEL; break;
        default: return NULL;
        }
    }
    OSVERSIONINFOEXW version = { .dwOSVersionInfoSize = sizeof version };
    typedef LONG (WINAPI *VersionFn)(OSVERSIONINFOEXW *);
    VersionFn rtl = (VersionFn)GetProcAddress(GetModuleHandleW(L"ntdll.dll"), "RtlGetVersion");
    if (!rtl || rtl(&version) != 0) return NULL;
    if (cpu == PROCESSOR_ARCHITECTURE_INTEL && !IsProcessorFeaturePresent(PF_XMMI64_INSTRUCTIONS_AVAILABLE)) return NULL;
    return select_payload(cpu, version.dwMajorVersion, version.dwMinorVersion, version.wServicePackMajor);
}

static int cancelled(Download *d) { return WaitForSingleObject(d->cancelled, 0) == WAIT_OBJECT_0; }

static BOOL download(Download *d, HANDLE out, HCRYPTHASH digest) {
    const Payload *p = d->file;
    HINTERNET session = NULL, server = NULL, request = NULL;
    HANDLE input = INVALID_HANDLE_VALUE;
    BOOL ok = FALSE;
    DWORD total = 0;
    wchar_t path[1600], cache[MAX_PATH];
    if (d->test_dir && GetEnvironmentVariableW(L"ANTHILL_SETUP_TEST_CACHE", cache, MAX_PATH) > 0) {
        if (FAILED(StringCchPrintfW(path, 1600, L"%ls\\%ls", cache, p->name))) goto done;
        input = CreateFileW(path, GENERIC_READ, FILE_SHARE_READ, NULL, OPEN_EXISTING, 0, NULL);
        if (input == INVALID_HANDLE_VALUE) goto done;
    } else {
        session = WinHttpOpen(L"Aardvarkland Anthill Installer", WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
                              WINHTTP_NO_PROXY_NAME, WINHTTP_NO_PROXY_BYPASS, 0);
        if (!session) goto done;
        // Windows 7 does not include TLS 1.2 in the original WinHTTP defaults.
        DWORD protocols = WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2 | 0x2000; /* TLS 1.3, if supported */
        if (!WinHttpSetOption(session, WINHTTP_OPTION_SECURE_PROTOCOLS, &protocols, sizeof protocols)) {
            protocols = WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2;
            if (!WinHttpSetOption(session, WINHTTP_OPTION_SECURE_PROTOCOLS, &protocols, sizeof protocols)) goto done;
        }
        WinHttpSetTimeouts(session, 8000, 10000, 15000, 20000);
        server = WinHttpConnect(session, L"github.com", INTERNET_DEFAULT_HTTPS_PORT, 0);
        if (!server || FAILED(StringCchPrintfW(path, 1600,
            L"/MaxmilianBaron/Aardvarkland-Anthill/releases/download/%ls/%ls", release_tag, p->name))) goto done;
        request = WinHttpOpenRequest(server, L"GET", path, NULL, WINHTTP_NO_REFERER, WINHTTP_DEFAULT_ACCEPT_TYPES, WINHTTP_FLAG_SECURE);
        if (!request || !WinHttpSendRequest(request, NULL, 0, NULL, 0, 0, 0) || !WinHttpReceiveResponse(request, NULL)) goto done;
        DWORD status = 0, cb = sizeof status;
        if (!WinHttpQueryHeaders(request, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                WINHTTP_HEADER_NAME_BY_INDEX, &status, &cb, WINHTTP_NO_HEADER_INDEX) || status != 200) goto done;
    }
    unsigned char block[32768];
    while (!cancelled(d)) {
        DWORD count = 0, written = 0;
        if (request ? !WinHttpReadData(request, block, sizeof block, &count) : !ReadFile(input, block, sizeof block, &count, NULL)) goto done;
        if (count == 0) break;
        if (count > p->size - total || !CryptHashData(digest, block, count, 0) ||
                !WriteFile(out, block, count, &written, NULL) || written != count) goto done;
        total += count;
        if (d->window) PostMessageW(d->window, progress_msg, (WPARAM)((uint64_t)total * 100 / p->size), 0);
    }
    if (!cancelled(d) && total == p->size) {
        BYTE result[32]; DWORD size = sizeof result;
        ok = CryptGetHashParam(digest, HP_HASHVAL, result, &size, 0) && size == sizeof result &&
             memcmp(result, p->sha256, sizeof result) == 0 && FlushFileBuffers(out);
    }
done:
    if (input != INVALID_HANDLE_VALUE) CloseHandle(input);
    if (request) WinHttpCloseHandle(request);
    if (server) WinHttpCloseHandle(server);
    if (session) WinHttpCloseHandle(session);
    return ok;
}

static DWORD WINAPI install(void *context) {
    Download *d = context;
    DWORD code = 1;
    GUID id;
    wchar_t temp[MAX_PATH], guid[64], dir[MAX_PATH] = L"", file[MAX_PATH] = L"", command[32768];
    HCRYPTPROV provider = 0; HCRYPTHASH hash = 0;
    HANDLE out = INVALID_HANDLE_VALUE;
    BOOL made = FALSE;
    DWORD n = GetTempPathW(MAX_PATH, temp);
    if (n == 0 || n >= MAX_PATH || FAILED(CoCreateGuid(&id)) || !StringFromGUID2(&id, guid, 64)) goto done;
    if (FAILED(StringCchPrintfW(dir, MAX_PATH, L"%lsAnthill-%ls", temp, guid)) || !CreateDirectoryW(dir, NULL)) goto done;
    made = TRUE;
    if (FAILED(StringCchPrintfW(file, MAX_PATH, L"%ls\\Setup.exe", dir))) goto done;
    out = CreateFileW(file, GENERIC_WRITE, 0, NULL, CREATE_NEW, FILE_ATTRIBUTE_NORMAL, NULL);
    if (out == INVALID_HANDLE_VALUE || !CryptAcquireContextW(&provider, NULL, NULL, PROV_RSA_AES, CRYPT_VERIFYCONTEXT) ||
        !CryptCreateHash(provider, CALG_SHA_256, 0, 0, &hash) || !download(d, out, hash)) goto done;
    CloseHandle(out); out = INVALID_HANDLE_VALUE;
    if (d->test_dir) {
        if (wcschr(d->test_dir, L'"') || FAILED(StringCchPrintfW(command, 32768, L"\"%ls\" --test-directory \"%ls\"", file, d->test_dir))) goto done;
    } else if (FAILED(StringCchPrintfW(command, 32768, L"\"%ls\" --from-download", file))) goto done;
    if (cancelled(d)) goto done;
    STARTUPINFOW si = {.cb = sizeof si};
    PROCESS_INFORMATION pi;
    if (!CreateProcessW(file, command, NULL, NULL, FALSE, 0, NULL, dir, &si, &pi)) goto done;
    if (d->window) PostMessageW(d->window, progress_msg, 101, 0);
    WaitForSingleObject(pi.hProcess, INFINITE);
    GetExitCodeProcess(pi.hProcess, &code);
    CloseHandle(pi.hProcess); CloseHandle(pi.hThread);
done:
    if (hash) CryptDestroyHash(hash);
    if (provider) CryptReleaseContext(provider, 0);
    if (out != INVALID_HANDLE_VALUE) CloseHandle(out);
    if (made) { if (file[0]) DeleteFileW(file); RemoveDirectoryW(dir); }
    if (d->window) PostMessageW(d->window, done_msg, code, 0);
    return code;
}

static void remove_self_after_install(void) {
    wchar_t file[MAX_PATH], sys[MAX_PATH], ps[MAX_PATH], pid[32];
    DWORD n = GetModuleFileNameW(NULL, file, MAX_PATH);
    if (!n || n >= MAX_PATH || !GetSystemDirectoryW(sys, MAX_PATH)) return;
    if (FAILED(StringCchPrintfW(ps, MAX_PATH, L"%ls\\WindowsPowerShell\\v1.0\\powershell.exe", sys))) return;
    StringCchPrintfW(pid, 32, L"%lu", GetCurrentProcessId());
    SetEnvironmentVariableW(L"ANTHILL_COMPLETED_SETUP", file);
    SetEnvironmentVariableW(L"ANTHILL_COMPLETED_PID", pid);
    wchar_t cmd[] = L"powershell -NoProfile -NoLogo -NonInteractive -Command \""
        L"$p=Get-Process -Id ([int]$env:ANTHILL_COMPLETED_PID) -ErrorAction SilentlyContinue; "
        L"if($p){$null=$p.WaitForExit(30000)}; Remove-Item -LiteralPath $env:ANTHILL_COMPLETED_SETUP -ErrorAction SilentlyContinue\"";
    STARTUPINFOW si = {.cb = sizeof si}; PROCESS_INFORMATION pi;
    if (CreateProcessW(ps, cmd, NULL, NULL, FALSE, CREATE_NO_WINDOW, NULL, NULL, &si, &pi)) {
        CloseHandle(pi.hThread); CloseHandle(pi.hProcess);
    }
}
static LRESULT CALLBACK window_proc(HWND w, UINT msg, WPARAM p, LPARAM l) {
    Download *d = (Download *)GetWindowLongPtrW(w, GWLP_USERDATA);
    if (msg == WM_NCCREATE) {
        d = (Download *)((CREATESTRUCTW *)l)->lpCreateParams;
        SetWindowLongPtrW(w, GWLP_USERDATA, (LONG_PTR)d);
    }
    switch (msg) {
    case WM_CREATE:
        CreateWindowW(L"STATIC", L"Downloading and verifying the game for this PC…",
            WS_CHILD | WS_VISIBLE, 18, 17, 398, 28, w, NULL, NULL, NULL);
        bar = CreateWindowW(PROGRESS_CLASSW,L"",WS_CHILD|WS_VISIBLE,18,51,390,18,w,NULL,NULL,NULL);
        SendMessageW(bar, PBM_SETRANGE32, 0, 100); return 0;
    case WM_CLOSE: if (d) SetEvent(d->cancelled); ShowWindow(w, SW_HIDE); return 0;
    case progress_msg:
        if (p > 100) ShowWindow(w, SW_HIDE); else SendMessageW(bar, PBM_SETPOS, p, 0);
        return 0;
    case done_msg: PostQuitMessage((int)p); return 0;
    default: return DefWindowProcW(w,msg,p,l);
    }
}

int WINAPI wWinMain(HINSTANCE module, HINSTANCE previous, PWSTR raw, int show) {
    (void)previous; (void)raw; (void)show;
    int argc; wchar_t **argv = CommandLineToArgvW(GetCommandLineW(), &argc);
    if (!argv) return 1;
    const Payload *payload = native_payload();
    if (argc == 2 && !wcscmp(argv[1], L"--check-selection")) {
        return !(select_payload(9,6,1,1) == &payload_win7_x64 && select_payload(0,6,1,1) == &payload_win7_x86 &&
            select_payload(9,6,1,0) == NULL && select_payload(9,6,0,2) == NULL &&
            select_payload(9,6,2,0) == &payload_win7_x64 && select_payload(0,6,3,0) == &payload_win7_x86 &&
            select_payload(9,10,0,0) == &payload_x64 && select_payload(0,10,0,0) == &payload_x86 &&
            select_payload(12,10,0,0) == &payload_arm64 && select_payload(5,6,2,0) == NULL);
    }
    int testing = argc == 3 && !wcscmp(argv[1], L"--test-directory");
    if (argc == 2 && !wcscmp(argv[1], L"--detect")) {
        if (!payload) return 2;
        char name[128]; DWORD wrote;
        int count = WideCharToMultiByte(CP_UTF8,0,payload->name,-1,name,sizeof name-2,NULL,NULL);
        if (count > 0) { name[count-1]='\n'; WriteFile(GetStdHandle(STD_OUTPUT_HANDLE),name,count,&wrote,NULL); }
        return 0;
    }
    if (!testing && argc != 1) return 2;
    if (!payload) {
        if (!testing) MessageBoxW(NULL,L"This game requires Windows 7 SP1 or later on a compatible desktop processor.",caption,MB_ICONINFORMATION);
        return 2;
    }
    Download d = {payload, testing ? argv[2] : NULL, NULL, CreateEventW(NULL, TRUE, FALSE, NULL)};
    if (!d.cancelled) return 1;
    if (testing) return (int)install(&d);
    INITCOMMONCONTROLSEX controls = {sizeof controls, ICC_PROGRESS_CLASS}; InitCommonControlsEx(&controls);
    WNDCLASSW wc = {0}; wc.hInstance=module; wc.lpszClassName=L"AnthillDownload"; wc.lpfnWndProc=window_proc;
    wc.hCursor=LoadCursorW(NULL,IDC_ARROW); wc.hIcon=LoadIconW(module,MAKEINTRESOURCEW(101));
    wc.hbrBackground=(HBRUSH)(COLOR_WINDOW+1);
    if (!RegisterClassW(&wc)) return 1;
    d.window=CreateWindowW(wc.lpszClassName,caption,WS_OVERLAPPED|WS_CAPTION|WS_SYSMENU|WS_VISIBLE,
        CW_USEDEFAULT,CW_USEDEFAULT,440,124,NULL,NULL,module,&d);
    if (!d.window) return 1;
    HANDLE thread=CreateThread(NULL,0,install,&d,0,NULL);
    if (!thread) return 1;
    MSG message = {0};
    while (GetMessageW(&message,NULL,0,0)>0) { TranslateMessage(&message); DispatchMessageW(&message); }
    WaitForSingleObject(thread,INFINITE); CloseHandle(thread);
    int code=(int)message.wParam;
    if (code == setup_installed) { remove_self_after_install(); code=0; }
    else if (code && !cancelled(&d))
        MessageBoxW(NULL,L"Setup could not download or verify the game. Check your connection or use the offline installer for your system on the releases page.",caption,MB_ICONERROR);
    CloseHandle(d.cancelled); LocalFree(argv);
    return code;
}
