/**
 * Shared formatting utilities using standard JavaScript APIs
 */

/**
 * Formats a duration in seconds to MM:SS format (e.g. 00:08, 01:45).
 */
export function formatTimer(totalSeconds: number): string {
  const total = Math.max(0, Math.round(totalSeconds));
  const mins = Math.floor(total / 60);
  const secs = total % 60;
  return `${String(mins).padStart(2, '0')}:${String(secs).padStart(2, '0')}`;
}

/**
 * Formats a timestamp into localized "HH:mm · DD/MM/YYYY" format using Intl/Date APIs.
 */
export function formatTimestamp(timestamp: string | number, fallbackFormatted?: string): string {
  if (fallbackFormatted) return fallbackFormatted;
  if (!timestamp) return '';
  try {
    const d = new Date(timestamp);
    if (!isNaN(d.getTime())) {
      const timeStr = d.toLocaleTimeString('vi-VN', {
        hour: '2-digit',
        minute: '2-digit',
        hour12: false,
      });
      const dateStr = d.toLocaleDateString('vi-VN', {
        day: '2-digit',
        month: '2-digit',
        year: 'numeric',
      });
      return `${timeStr} · ${dateStr}`;
    }
  } catch {}
  return typeof timestamp === 'string'
    ? timestamp.split('.')[0].replace('T', ' ')
    : String(timestamp);
}
