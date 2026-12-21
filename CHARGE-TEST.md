# Switch 1 Direct HCI charge experiment

Based on DurantTL/JoyPair fix/insignia-6655-8771 at e8719b77cf21d02a83da247ae679c6178a8b2e73.
For the Insignia 6655:8771 and Yoventrax 9.21 pair. The probes read telemetry only.
They cannot force charging or guarantee wakefulness.

## Build and run

Extract the whole archive. In x64 Developer PowerShell with Rust MSVC 1.99+,
VS C++ Build Tools and SDK 26100, run ` .\build-windows.ps1 ` from this directory.
Quit any running JoyPair from the tray before each run. Keep the existing Instant
Wake setup. No driver rebinding is needed. Keep Windows awake and games closed.

1. Start below full. Remove the controllers from power and rest them for 10 minutes.
   Briefly wake each and record L and R separately using the same reader and load.
   Use WebHID only if already accessible. With Direct HCI, use the first logged
   voltage after a fresh wake out of the grip instead, both before and after.
2. For a control, run the new executable normally with the variable unset. Put
   the controllers in the powered grip for 30 minutes. Record disconnect times.
   Remove, rest for 10 minutes and repeat the brief reading. For separate Direct HCI
   measurements use a fresh one-minute probe session outside the grip.
3. Repeat at similar starting voltages with the same cable, grip and duration.
   Start the following from the extracted folder and wake the controllers in the grip.
   The child inherits the setting. Clearing it immediately keeps future launches off.

~~~powershell
$env:JOYPAIR_CHARGE_MINUTES = '30'
Start-Process .\target\release\joypair.exe
Remove-Item Env:JOYPAIR_CHARGE_MINUTES
~~~

With default logging, follow the newest log once the app has started.

~~~powershell
$log = Get-ChildItem "$env:LOCALAPPDATA\JoyPair\logs\joypair-*.log" |
    Sort-Object LastWriteTime -Descending | Select-Object -First 1
Get-Content $log.FullName -Wait | Select-String 'charge-probe|Link silent|disconnect'
~~~

Ctrl+C ends the viewer. Quit JoyPair from the tray to end the experiment.
Example entries with synthetic addresses follow. Timestamps come from JoyPair's logger.

~~~text
2026-01-01T12:00:30Z INFO joypair::direct_hci::hci::charge: charge-probe 02:AA:BB:CC:DD:19 JoyConLeft raw=1462 mV=3655.0
2026-01-01T12:00:45Z INFO joypair::direct_hci::hci::charge: charge-probe 02:AA:BB:CC:DD:19 JoyConLeft gpio=0x17
~~~

## What to compare

Subtract rested before from rested after for each side. Repeated positive changes
larger than normal reading scatter suggest net gain. Negative changes suggest drain.
Near-zero is inconclusive. Compare each change and connected time with the control.
An immediate powered voltage rise alone proves little. For grip detection compare
GPIO in separate plugged and removed runs. Original examples are 0x17 attached and
0x14 removed. Clone values and the raw × 2.5 mV conversion may differ.
See [original protocol notes](https://github.com/dekuNukem/Nintendo_Switch_Reverse_Engineering/blob/master/bluetooth_hid_subcommands_notes.md#L383-L440).

## Limits

Unset, zero or invalid duration disables polling. A positive whole number of minutes
(1–65535) starts a separate timer on each new connection, including reconnects.
Only identified Direct HCI Joy-Cons are polled after setup. Voltage is due every
30 seconds and GPIO at 45 seconds then every five minutes. Busy traffic can delay reads.
An ACK timeout takes two seconds with no immediate retry. A GPIO error disables GPIO.
Three consecutive voltage failures or three consecutive raw readings at least 1680
stop both probes for that connection. Look for `ACK timeout`, `invalid response` or
`stopped`. Disconnect discards that controller's timer. Removing the grip alone
does not end polling. These limits stop software queries only. They do not cut power.
Supervise charging and if the device becomes unusually hot, disconnect power when safe.
