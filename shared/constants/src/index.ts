export const DEFAULT_FOCUS_SETTINGS = {
  focusDurationMinutes: 25,
  shortBreakMinutes: 5,
  longBreakMinutes: 15,
  longBreakInterval: 4,
  autoStartBreaks: false,
  mandatoryBreaks: false,
} as const;

export const NATIVE_MESSAGING_HOST_NAME = "com.tabbit.desktop";
export const CHROMIUM_EXTENSION_ID = "tabbit-dev-extension";
export const FIREFOX_EXTENSION_ID = "tabbit@tabbit.desktop";
export const IPC_PIPE_NAME_WINDOWS = "\\\\.\\pipe\\tabbit-ipc";
export const IPC_SOCKET_NAME_MACOS = "tabbit.sock";
