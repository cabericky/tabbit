import { useState } from "react";
import type {
  MonitoringPermissionStatus,
  MonitoringSettings,
} from "@tabbit/types";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";

interface SettingsPageProps {
  monitoringSettings: MonitoringSettings;
  permissions: MonitoringPermissionStatus | null;
  onUpdateMonitoring: (next: MonitoringSettings) => Promise<void>;
  onClearHistory: () => Promise<void>;
}

export function SettingsPage({
  monitoringSettings,
  permissions,
  onUpdateMonitoring,
  onClearHistory,
}: SettingsPageProps) {
  const [confirmClear, setConfirmClear] = useState(false);

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-semibold tracking-tight">Settings</h1>
        <p className="text-sm text-muted-foreground">
          Manage activity monitoring, OS permissions, and local privacy controls.
        </p>
      </div>

      <Card>
        <CardHeader>
          <CardTitle>Desktop Activity Monitoring</CardTitle>
        </CardHeader>
        <CardContent className="space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-4">
            <div>
              <p className="text-sm font-medium">Foreground App Tracking</p>
              <p className="text-xs text-muted-foreground">
                Counts active foreground application usage locally in SQLite.
              </p>
            </div>
            <Button
              type="button"
              variant={monitoringSettings.enabled ? "default" : "outline"}
              size="sm"
              onClick={() =>
                onUpdateMonitoring({
                  ...monitoringSettings,
                  enabled: !monitoringSettings.enabled,
                })
              }
            >
              {monitoringSettings.enabled ? "Monitoring Enabled" : "Monitoring Paused"}
            </Button>
          </div>

          <div className="flex flex-wrap items-center justify-between gap-4 border-t pt-4">
            <div>
              <label
                htmlFor="idle-threshold-select"
                className="text-sm font-medium"
              >
                Idle Inactivity Threshold
              </label>
              <p className="text-xs text-muted-foreground">
                Stop counting active usage after no keyboard or mouse input.
              </p>
            </div>
            <select
              id="idle-threshold-select"
              value={monitoringSettings.idleThresholdSeconds}
              onChange={(e) =>
                onUpdateMonitoring({
                  ...monitoringSettings,
                  idleThresholdSeconds: Number(e.target.value),
                })
              }
              className="h-9 rounded-lg border border-input bg-background px-3 text-sm outline-none focus:ring-2 focus:ring-ring"
            >
              <option value={60}>1 minute</option>
              <option value={120}>2 minutes</option>
              <option value={300}>5 minutes</option>
              <option value={600}>10 minutes</option>
            </select>
          </div>
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>Monitoring Permissions</CardTitle>
        </CardHeader>
        <CardContent className="space-y-2 text-sm">
          <div className="flex items-center justify-between">
            <span className="text-muted-foreground">Platform</span>
            <span className="font-medium capitalize">
              {permissions?.platform ?? "unknown"}
            </span>
          </div>
          <div className="flex items-center justify-between">
            <span className="text-muted-foreground">Permission Status</span>
            <span className="font-medium">
              {permissions?.granted ? "Granted" : "Action Required"}
            </span>
          </div>
          <p className="text-xs text-muted-foreground">
            {permissions?.message ?? "Checking OS monitoring permissions..."}
          </p>
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>Privacy &amp; Data Controls</CardTitle>
        </CardHeader>
        <CardContent className="flex flex-wrap items-center justify-between gap-4">
          <div>
            <p className="text-sm font-medium">Local Activity History</p>
            <p className="text-xs text-muted-foreground">
              All activity records stay on this device. You can delete your logged history anytime.
            </p>
          </div>
          {confirmClear ? (
            <div className="flex items-center gap-2">
              <Button
                type="button"
                size="sm"
                variant="outline"
                onClick={() => setConfirmClear(false)}
              >
                Cancel
              </Button>
              <Button
                type="button"
                size="sm"
                className="bg-red-600 text-white hover:bg-red-700"
                onClick={async () => {
                  await onClearHistory();
                  setConfirmClear(false);
                }}
              >
                Confirm Delete
              </Button>
            </div>
          ) : (
            <Button
              type="button"
              size="sm"
              variant="outline"
              onClick={() => setConfirmClear(true)}
            >
              Clear Activity History
            </Button>
          )}
        </CardContent>
      </Card>
    </div>
  );
}
