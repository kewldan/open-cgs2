// What the device reports: the state keys of docs/panel.md.
export interface Sensors {
  temperature: number | null;
  humidity: number | null;
  co2: number | null;
  tvoc: number | null;
  illuminance: number | null;
  pm25: number | null;
  pm10: number | null;
  noise: number | null;
  battery: number | null;
  charging: boolean | null;
}
export interface Network {
  ssid: string;
  rssi: number;
  secure: boolean;
  saved: boolean;
}
export interface Wifi {
  enabled: boolean;
  state: string;
  ssid: string;
  ip: string;
  rssi: number | null;
  secure: boolean;
  networks: Network[];
  saved: string[];
  busy: string | null;
  event: { kind: "password" | "timeout" | "failed" | "forgot" | "forget-failed"; ssid: string; n: number } | null;
}
export interface PlugState {
  paired: boolean;
  name?: string;
  online?: boolean;
  on?: boolean;
  volts?: number | null;
  amps?: number | null;
  watts?: number | null;
  pairing?: string;
  error?: string;
}
export interface Update {
  state: "downloading" | "installing" | "restarting" | "done" | "failed";
  version: string;
  from: string;
  progress: number;
  at: number;
}
export interface SystemState {
  version: string;
  uptime: number;
  load: number;
  memory: { total: number; available: number };
  storage: { total: number; free: number };
  kernel: string;
  firmware: string;
  soc_temperature: number | null;
}
export interface DeviceState {
  sensors?: Partial<Sensors>;
  screen?: { on: boolean; level: number };
  wifi?: Partial<Wifi>;
  plug?: PlugState;
  update?: Update | null;
  system?: Partial<SystemState>;
  ringtones?: { key: string; name: string }[];
}

export const updateBusy = (u: Update | null | undefined): boolean =>
  !!u && ["downloading", "installing", "restarting"].includes(u.state);
