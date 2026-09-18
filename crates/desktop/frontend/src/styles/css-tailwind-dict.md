# CSS to Tailwind Reference Cheat-Sheet

> Auto-generated from `dashboard.css` on 2026-09-18.
> Use this dictionary to replace legacy CSS class names with standard Tailwind utility classes in your components.

## Component Groups

| Component Class | Base Tailwind Utilities | Modifiers / States |
| :--- | :--- | :--- |
| `.desktop-app-container` | `min-h-screen flex flex-col bg-[var(--bg-canvas)] text-[var(--text-primary)]` | _None_ |
| `.desktop-system-bar` | `h-[44px] bg-[var(--bg-surface)] [border-bottom:1px_solid_var(--border-subtle)] flex items-center justify-between px-[24px] py-[0] select-none` | _None_ |
| `.sys-brand` | `flex items-center gap-[10px] font-[600] text-[13px] tracking-[-0.01em] text-[var(--text-primary)]` | _None_ |
| `.sys-info` | `flex items-center gap-[16px]` | _None_ |
| `.status-badge` | `inline-flex items-center gap-[6px] px-[10px] py-[3px] rounded-full bg-[var(--pastel-green-bg)] text-[var(--pastel-green-text)] border border-[var(--pastel-green-border)] text-[11px] font-[500] tracking-[0.02em]` | **.error**: `bg-[var(--pastel-red-bg)] text-[var(--pastel-red-text)] border-[var(--pastel-red-border)]`<br>**.warning**: `bg-[var(--pastel-yellow-bg)] text-[var(--pastel-yellow-text)] border-[var(--pastel-yellow-border)]` |
| `.status-badge-dot` | `w-[6px] h-[6px] rounded-full bg-current` | _None_ |
| `.desktop-workspace` | `flex-[1] w-full max-w-[1440px] mx-[auto] my-[0] box-border !pt-[28px] !px-[24px] !pb-[32px]` | _None_ |
| `.window-card` | `bg-[var(--bg-surface)] border border-[var(--border-subtle)] rounded-[12px] flex flex-col [box-shadow:var(--shadow-soft)] overflow-hidden` | _None_ |
| `.window-header` | `px-[20px] py-[14px] bg-[var(--bg-surface-elevated)] [border-bottom:1px_solid_var(--border-subtle)] flex items-center justify-between` | _None_ |
| `.window-title` | `text-[13px] font-[600] tracking-[-0.01em] text-[var(--text-primary)] flex items-center gap-[8px]` | _None_ |
| `.settings-panel` | `p-[22px] flex flex-col gap-[22px] overflow-y-auto` | _None_ |
| `.form-group` | `flex flex-col gap-[8px]` | _None_ |
| `.form-label` | `text-[11px] font-[600] text-[var(--text-secondary)] uppercase tracking-wider flex justify-between items-center` | _None_ |
| `.form-hint` | `text-[11px] text-[var(--text-secondary)] font-[400] normal-case leading-[1.4]` | **.code**: `font-[var(--font-mono)] bg-[var(--bg-surface-elevated)] border border-[var(--border-subtle)] px-[4px] py-px rounded-[4px] text-[11px] text-[var(--text-primary)]` |
| `.settings-card` | `bg-[var(--bg-surface)] border border-[var(--border-subtle)] rounded-[8px] p-[16px] flex flex-col gap-[12px]` | _None_ |
| `.settings-card-header` | `flex justify-between items-center` | _None_ |
| `.card-title` | `text-[12px] font-[600] text-[var(--text-primary)] tracking-[-0.01em] flex items-center gap-[6px]` | _None_ |
| `.card-desc` | `text-[11px] text-[var(--text-secondary)] leading-[1.45]` | _None_ |
| `.input-wrapper` | `relative flex items-center` | _None_ |
| `.text-input` | `relative w-full bg-[var(--bg-surface-elevated)] border border-[var(--border-subtle)] rounded-[6px] pl-[12px] pr-[36px] py-[8px] text-[var(--text-primary)] font-[var(--font-mono)] text-[12px] tracking-[0.02em] [transition:border-color_0.15s,_background_0.15s]` | **focus**: `focus:outline-[none] focus:border-[var(--text-primary)] focus:bg-[#ffffff]` |
| `.input-btn-right` | `absolute right-[8px] top-1/2 -translate-y-1/2 bg-transparent border-none text-[var(--text-secondary)] cursor-pointer p-[4px] flex items-center rounded-[4px] [transition:color_0.15s,_background_0.15s]` | **hover**: `hover:text-[var(--text-primary)] hover:bg-[var(--bg-surface-hover)]` |
| `.key-display` | `flex-[1] min-w-[0] overflow-hidden overflow-ellipsis whitespace-nowrap` | _None_ |
| `.input-icon-btn` | `absolute right-[8px] bg-transparent border-none text-[var(--text-secondary)] cursor-pointer p-[4px] flex items-center rounded-[4px]` | **hover**: `hover:text-[var(--text-primary)] hover:bg-[var(--bg-surface-hover)]` |
| `.btn-primary` | `bg-[#111111] text-[#ffffff] border-none text-[12px] font-[500] px-[14px] py-[7px] rounded-[6px] cursor-pointer inline-flex items-center justify-center gap-[6px] [transition:background_0.15s,_transform_0.1s]` | **hover**: `hover:bg-[#333333]`<br>**active**: `active:scale-[0.98]`<br>**disabled**: `disabled:opacity-60 disabled:cursor-not-allowed` |
| `.btn-secondary` | `bg-[var(--bg-surface-elevated)] border border-[var(--border-subtle)] text-[var(--text-primary)] text-[12px] font-[500] px-[12px] py-[7px] rounded-[6px] cursor-pointer inline-flex items-center justify-center gap-[6px] [transition:background_0.15s,_border-color_0.15s]` | **hover**: `hover:bg-[var(--bg-surface-hover)] hover:border-[#d5d5d3]`<br>**disabled**: `disabled:opacity-60 disabled:cursor-not-allowed` |
| `.hotkey-display` | `bg-[var(--bg-surface-elevated)] border border-[var(--border-subtle)] rounded-[6px] px-[14px] py-[10px] flex items-center justify-between` | _None_ |
| `.hotkey-badges` | `flex items-center gap-[6px]` | **.kbd**: `bg-[var(--bg-surface)] border border-[var(--border-subtle)] px-[8px] py-[3px] rounded-[4px] text-[12px] font-[600]` |
| `.hotkey-edit-box` | `flex flex-col gap-[8px]` | _None_ |
| `.hotkey-inline-inputs` | `flex gap-[8px]` | _None_ |
| `.segmented-control` | `grid grid-cols-[1fr_1fr_1fr] bg-[var(--bg-surface-elevated)] p-[3px] rounded-[6px] border border-[var(--border-subtle)] gap-[3px]` | _None_ |
| `.segment-btn` | `bg-transparent border-none text-[var(--text-secondary)] text-[11px] font-[500] px-[6px] py-[8px] rounded-[4px] cursor-pointer [transition:all_0.15s] text-center` | **hover**: `hover:text-[var(--text-primary)]`<br>**.active**: `bg-[#111111] text-[#ffffff] font-[600]` |
| `.tag` | `inline-flex items-center gap-[4px] text-[10px] font-[500] px-[7px] py-[2px] rounded-full font-[var(--font-mono)] bg-[var(--bg-surface-elevated)] text-[var(--text-secondary)] border border-[var(--border-subtle)]` | _None_ |
| `.tag-blue` | `bg-[var(--pastel-blue-bg)] text-[var(--pastel-blue-text)] border-[var(--pastel-blue-border)]` | _None_ |
| `.tag-green` | `bg-[var(--pastel-green-bg)] text-[var(--pastel-green-text)] border-[var(--pastel-green-border)]` | _None_ |
| `.tag-yellow` | `bg-[var(--pastel-yellow-bg)] text-[var(--pastel-yellow-text)] border-[var(--pastel-yellow-border)]` | _None_ |
| `.tag-red` | `bg-[var(--pastel-red-bg)] text-[var(--pastel-red-text)] border-[var(--pastel-red-border)]` | _None_ |
| `.cache-card` | `bg-[var(--bg-surface-elevated)] border border-[var(--border-subtle)] rounded-[8px] p-[16px] flex flex-col gap-[12px]` | _None_ |
| `.cache-meta` | `flex justify-between items-center` | _None_ |
| `.cache-title` | `text-[12px] font-[600] text-[var(--text-primary)] tracking-[-0.01em]` | _None_ |
| `.cache-size` | `font-[var(--font-mono)] text-[11px] font-[500] text-[var(--pastel-blue-text)] bg-[var(--pastel-blue-bg)] border border-[var(--pastel-blue-border)] px-[7px] py-[2px] rounded-full` | _None_ |
| `.cache-desc` | `text-[12px] text-[var(--text-secondary)] leading-normal` | _None_ |
| `.btn-purge` | `bg-[var(--bg-surface)] border border-[var(--border-subtle)] text-[var(--text-primary)] font-[var(--font-sans)] text-[12px] font-[500] px-[12px] py-[8px] rounded-[6px] cursor-pointer flex items-center justify-center gap-[8px] [transition:all_0.15s]` | **hover**: `hover:bg-[var(--bg-surface-hover)] hover:border-[#D5D5D3]`<br>**active**: `active:scale-[0.98]` |
| `.history-panel` | `flex flex-col h-full` | _None_ |
| `.history-count` | `text-[11px] text-[var(--text-secondary)] font-[var(--font-mono)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] px-[8px] py-[2px] rounded-full` | _None_ |
| `.target-app-banner` | `bg-[var(--bg-surface-elevated)] border border-[var(--border-subtle)] rounded-[8px] px-[16px] py-[14px] flex items-center justify-between` | _None_ |
| `.target-title` | `text-[12px] font-[600] text-[var(--text-primary)] flex items-center gap-[6px]` | _None_ |
| `.target-desc` | `text-[11px] text-[var(--text-secondary)] mt-[3px]` | _None_ |
| `.target-input-sim` | `bg-[var(--bg-surface)] border border-[var(--border-subtle)] rounded-[6px] px-[14px] py-[10px] text-[var(--text-primary)] text-[13px] font-[var(--font-sans)] [transition:border-color_0.2s,_background_0.2s]` | **focus**: `focus:outline-[none] focus:border-[var(--text-primary)]`<br>**.injected-flash**: `border-[var(--pastel-green-text)] bg-[var(--pastel-green-bg)]` |
| `.history-header-actions` | `flex items-center gap-[8px]` | _None_ |
| `.history-list` | `px-[20px] py-[16px] flex flex-col gap-[12px] overflow-y-auto flex-[1] min-h-[0]` | _None_ |
| `.history-empty-state` | `px-[24px] py-[48px] text-center text-[var(--text-secondary)] text-[13px] flex flex-col items-center gap-[8px]` | _None_ |
| `.history-item` | `bg-[var(--bg-surface)] border border-[var(--border-subtle)] rounded-[8px] px-[16px] py-[14px] flex flex-col gap-[10px] [transition:border-color_0.15s,_box-shadow_0.15s]` | **hover**: `hover:border-[#d5d5d3] hover:[box-shadow:0_2px_8px_rgba(0,_0,_0,_0.02)]` |
| `.history-top` | `flex justify-between items-center flex-wrap gap-[8px]` | _None_ |
| `.history-time` | `flex items-center gap-[6px] text-[11px] text-[var(--text-secondary)] font-[var(--font-mono)]` | _None_ |
| `.history-meta-tags` | `flex gap-[6px] items-center flex-wrap` | _None_ |
| `.history-text` | `text-[13px] leading-[1.6] text-[var(--text-primary)] whitespace-pre-wrap` | _None_ |
| `.history-actions` | `flex justify-between items-center flex-wrap gap-[8px] pt-[8px] [border-top:1px_solid_var(--border-light)]` | _None_ |
| `.audio-player-mini` | `flex items-center gap-[8px]` | **.audio-playing .wave-bar-mini**: `animate-[miniWave_0.6s_ease-in-out_infinite_alternate]`<br>**.audio-playing .wave-bar-mini:nth-child(1)**: `[animation-delay:0.1s]`<br>**.audio-playing .wave-bar-mini:nth-child(2)**: `[animation-delay:0.2s]`<br>**.audio-playing .wave-bar-mini:nth-child(3)**: `[animation-delay:0.4s]`<br>**.audio-playing .wave-bar-mini:nth-child(4)**: `[animation-delay:0.15s]`<br>**.audio-playing .wave-bar-mini:nth-child(5)**: `[animation-delay:0.3s]` |
| `.btn-play` | `w-[26px] h-[26px] rounded-[4px] bg-[#111111] text-[#ffffff] border-none cursor-pointer flex items-center justify-center [transition:background_0.15s]` | **hover**: `hover:bg-[#333333]` |
| `.mini-waveform` | `flex items-center gap-[2.5px] h-[16px] px-[4px] py-[0]` | _None_ |
| `.wave-bar-mini` | `w-[2px] h-[8px] bg-[var(--text-secondary)] rounded-[1px]` | _None_ |
| `.btn-tool` | `bg-[var(--bg-surface)] border border-[var(--border-subtle)] text-[var(--text-secondary)] text-[11px] font-[500] px-[9px] py-[5px] rounded-[4px] cursor-pointer flex items-center gap-[5px] [transition:all_0.15s]` | **hover**: `hover:text-[var(--text-primary)] hover:border-[#d5d5d3] hover:bg-[var(--bg-surface-hover)] hover:text-[var(--pastel-red-text)] hover:bg-[var(--pastel-red-bg)] hover:border-[var(--pastel-red-border)]` |

## Flat Class Lookup (All Rules)

| Selector | Tailwind Utility String |
| :--- | :--- |
| `desktop-app-container` | `min-h-screen flex flex-col bg-[var(--bg-canvas)] text-[var(--text-primary)]` |
| `desktop-system-bar` | `h-[44px] bg-[var(--bg-surface)] [border-bottom:1px_solid_var(--border-subtle)] flex items-center justify-between px-[24px] py-[0] select-none` |
| `sys-brand` | `flex items-center gap-[10px] font-[600] text-[13px] tracking-[-0.01em] text-[var(--text-primary)]` |
| `sys-info` | `flex items-center gap-[16px]` |
| `status-badge` | `inline-flex items-center gap-[6px] px-[10px] py-[3px] rounded-full bg-[var(--pastel-green-bg)] text-[var(--pastel-green-text)] border border-[var(--pastel-green-border)] text-[11px] font-[500] tracking-[0.02em]` |
| `status-badge.error` | `bg-[var(--pastel-red-bg)] text-[var(--pastel-red-text)] border-[var(--pastel-red-border)]` |
| `status-badge.warning` | `bg-[var(--pastel-yellow-bg)] text-[var(--pastel-yellow-text)] border-[var(--pastel-yellow-border)]` |
| `status-badge-dot` | `w-[6px] h-[6px] rounded-full bg-current` |
| `desktop-workspace` | `flex-[1] w-full max-w-[1440px] mx-[auto] my-[0] box-border !pt-[28px] !px-[24px] !pb-[32px]` |
| `window-card` | `bg-[var(--bg-surface)] border border-[var(--border-subtle)] rounded-[12px] flex flex-col [box-shadow:var(--shadow-soft)] overflow-hidden` |
| `window-header` | `px-[20px] py-[14px] bg-[var(--bg-surface-elevated)] [border-bottom:1px_solid_var(--border-subtle)] flex items-center justify-between` |
| `window-title` | `text-[13px] font-[600] tracking-[-0.01em] text-[var(--text-primary)] flex items-center gap-[8px]` |
| `settings-panel` | `p-[22px] flex flex-col gap-[22px] overflow-y-auto` |
| `form-group` | `flex flex-col gap-[8px]` |
| `form-label` | `text-[11px] font-[600] text-[var(--text-secondary)] uppercase tracking-wider flex justify-between items-center` |
| `form-hint` | `text-[11px] text-[var(--text-secondary)] font-[400] normal-case leading-[1.4]` |
| `form-hint code` | `font-[var(--font-mono)] bg-[var(--bg-surface-elevated)] border border-[var(--border-subtle)] px-[4px] py-px rounded-[4px] text-[11px] text-[var(--text-primary)]` |
| `settings-card` | `bg-[var(--bg-surface)] border border-[var(--border-subtle)] rounded-[8px] p-[16px] flex flex-col gap-[12px]` |
| `settings-card-header` | `flex justify-between items-center` |
| `card-title` | `text-[12px] font-[600] text-[var(--text-primary)] tracking-[-0.01em] flex items-center gap-[6px]` |
| `card-desc` | `text-[11px] text-[var(--text-secondary)] leading-[1.45]` |
| `input-wrapper` | `relative flex items-center` |
| `text-input` | `relative w-full bg-[var(--bg-surface-elevated)] border border-[var(--border-subtle)] rounded-[6px] pl-[12px] pr-[36px] py-[8px] text-[var(--text-primary)] font-[var(--font-mono)] text-[12px] tracking-[0.02em] [transition:border-color_0.15s,_background_0.15s]` |
| `input-btn-right` | `absolute right-[8px] top-1/2 -translate-y-1/2 bg-transparent border-none text-[var(--text-secondary)] cursor-pointer p-[4px] flex items-center rounded-[4px] [transition:color_0.15s,_background_0.15s]` |
| `input-btn-right:hover` | `hover:text-[var(--text-primary)] hover:bg-[var(--bg-surface-hover)]` |
| `key-display` | `flex-[1] min-w-[0] overflow-hidden overflow-ellipsis whitespace-nowrap` |
| `text-input:focus` | `focus:outline-[none] focus:border-[var(--text-primary)] focus:bg-[#ffffff]` |
| `input-icon-btn` | `absolute right-[8px] bg-transparent border-none text-[var(--text-secondary)] cursor-pointer p-[4px] flex items-center rounded-[4px]` |
| `input-icon-btn:hover` | `hover:text-[var(--text-primary)] hover:bg-[var(--bg-surface-hover)]` |
| `btn-primary` | `bg-[#111111] text-[#ffffff] border-none text-[12px] font-[500] px-[14px] py-[7px] rounded-[6px] cursor-pointer inline-flex items-center justify-center gap-[6px] [transition:background_0.15s,_transform_0.1s]` |
| `btn-primary:hover` | `hover:bg-[#333333]` |
| `btn-primary:active` | `active:scale-[0.98]` |
| `btn-primary:disabled` | `disabled:opacity-60 disabled:cursor-not-allowed` |
| `btn-secondary` | `bg-[var(--bg-surface-elevated)] border border-[var(--border-subtle)] text-[var(--text-primary)] text-[12px] font-[500] px-[12px] py-[7px] rounded-[6px] cursor-pointer inline-flex items-center justify-center gap-[6px] [transition:background_0.15s,_border-color_0.15s]` |
| `btn-secondary:hover` | `hover:bg-[var(--bg-surface-hover)] hover:border-[#d5d5d3]` |
| `btn-secondary:disabled` | `disabled:opacity-60 disabled:cursor-not-allowed` |
| `hotkey-display` | `bg-[var(--bg-surface-elevated)] border border-[var(--border-subtle)] rounded-[6px] px-[14px] py-[10px] flex items-center justify-between` |
| `hotkey-badges` | `flex items-center gap-[6px]` |
| `hotkey-badges kbd` | `bg-[var(--bg-surface)] border border-[var(--border-subtle)] px-[8px] py-[3px] rounded-[4px] text-[12px] font-[600]` |
| `hotkey-edit-box` | `flex flex-col gap-[8px]` |
| `hotkey-inline-inputs` | `flex gap-[8px]` |
| `segmented-control` | `grid grid-cols-[1fr_1fr_1fr] bg-[var(--bg-surface-elevated)] p-[3px] rounded-[6px] border border-[var(--border-subtle)] gap-[3px]` |
| `segment-btn` | `bg-transparent border-none text-[var(--text-secondary)] text-[11px] font-[500] px-[6px] py-[8px] rounded-[4px] cursor-pointer [transition:all_0.15s] text-center` |
| `segment-btn:hover` | `hover:text-[var(--text-primary)]` |
| `segment-btn.active` | `bg-[#111111] text-[#ffffff] font-[600]` |
| `tag` | `inline-flex items-center gap-[4px] text-[10px] font-[500] px-[7px] py-[2px] rounded-full font-[var(--font-mono)] bg-[var(--bg-surface-elevated)] text-[var(--text-secondary)] border border-[var(--border-subtle)]` |
| `tag-blue` | `bg-[var(--pastel-blue-bg)] text-[var(--pastel-blue-text)] border-[var(--pastel-blue-border)]` |
| `tag-green` | `bg-[var(--pastel-green-bg)] text-[var(--pastel-green-text)] border-[var(--pastel-green-border)]` |
| `tag-yellow` | `bg-[var(--pastel-yellow-bg)] text-[var(--pastel-yellow-text)] border-[var(--pastel-yellow-border)]` |
| `tag-red` | `bg-[var(--pastel-red-bg)] text-[var(--pastel-red-text)] border-[var(--pastel-red-border)]` |
| `cache-card` | `bg-[var(--bg-surface-elevated)] border border-[var(--border-subtle)] rounded-[8px] p-[16px] flex flex-col gap-[12px]` |
| `cache-meta` | `flex justify-between items-center` |
| `cache-title` | `text-[12px] font-[600] text-[var(--text-primary)] tracking-[-0.01em]` |
| `cache-size` | `font-[var(--font-mono)] text-[11px] font-[500] text-[var(--pastel-blue-text)] bg-[var(--pastel-blue-bg)] border border-[var(--pastel-blue-border)] px-[7px] py-[2px] rounded-full` |
| `cache-desc` | `text-[12px] text-[var(--text-secondary)] leading-normal` |
| `btn-purge` | `bg-[var(--bg-surface)] border border-[var(--border-subtle)] text-[var(--text-primary)] font-[var(--font-sans)] text-[12px] font-[500] px-[12px] py-[8px] rounded-[6px] cursor-pointer flex items-center justify-center gap-[8px] [transition:all_0.15s]` |
| `btn-purge:hover` | `hover:bg-[var(--bg-surface-hover)] hover:border-[#D5D5D3]` |
| `btn-purge:active` | `active:scale-[0.98]` |
| `history-panel` | `flex flex-col h-full` |
| `history-count` | `text-[11px] text-[var(--text-secondary)] font-[var(--font-mono)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] px-[8px] py-[2px] rounded-full` |
| `target-app-banner` | `bg-[var(--bg-surface-elevated)] border border-[var(--border-subtle)] rounded-[8px] px-[16px] py-[14px] flex items-center justify-between` |
| `target-title` | `text-[12px] font-[600] text-[var(--text-primary)] flex items-center gap-[6px]` |
| `target-desc` | `text-[11px] text-[var(--text-secondary)] mt-[3px]` |
| `target-input-sim` | `bg-[var(--bg-surface)] border border-[var(--border-subtle)] rounded-[6px] px-[14px] py-[10px] text-[var(--text-primary)] text-[13px] font-[var(--font-sans)] [transition:border-color_0.2s,_background_0.2s]` |
| `target-input-sim:focus` | `focus:outline-[none] focus:border-[var(--text-primary)]` |
| `target-input-sim.injected-flash` | `border-[var(--pastel-green-text)] bg-[var(--pastel-green-bg)]` |
| `history-header-actions` | `flex items-center gap-[8px]` |
| `history-list` | `px-[20px] py-[16px] flex flex-col gap-[12px] overflow-y-auto flex-[1] min-h-[0]` |
| `history-empty-state` | `px-[24px] py-[48px] text-center text-[var(--text-secondary)] text-[13px] flex flex-col items-center gap-[8px]` |
| `history-item` | `bg-[var(--bg-surface)] border border-[var(--border-subtle)] rounded-[8px] px-[16px] py-[14px] flex flex-col gap-[10px] [transition:border-color_0.15s,_box-shadow_0.15s]` |
| `history-item:hover` | `hover:border-[#d5d5d3] hover:[box-shadow:0_2px_8px_rgba(0,_0,_0,_0.02)]` |
| `history-top` | `flex justify-between items-center flex-wrap gap-[8px]` |
| `history-time` | `flex items-center gap-[6px] text-[11px] text-[var(--text-secondary)] font-[var(--font-mono)]` |
| `history-meta-tags` | `flex gap-[6px] items-center flex-wrap` |
| `history-text` | `text-[13px] leading-[1.6] text-[var(--text-primary)] whitespace-pre-wrap` |
| `history-actions` | `flex justify-between items-center flex-wrap gap-[8px] pt-[8px] [border-top:1px_solid_var(--border-light)]` |
| `audio-player-mini` | `flex items-center gap-[8px]` |
| `btn-play` | `w-[26px] h-[26px] rounded-[4px] bg-[#111111] text-[#ffffff] border-none cursor-pointer flex items-center justify-center [transition:background_0.15s]` |
| `btn-play:hover` | `hover:bg-[#333333]` |
| `mini-waveform` | `flex items-center gap-[2.5px] h-[16px] px-[4px] py-[0]` |
| `wave-bar-mini` | `w-[2px] h-[8px] bg-[var(--text-secondary)] rounded-[1px]` |
| `audio-player-mini.audio-playing .wave-bar-mini` | `animate-[miniWave_0.6s_ease-in-out_infinite_alternate]` |
| `audio-player-mini.audio-playing .wave-bar-mini:nth-child(1)` | `[animation-delay:0.1s]` |
| `audio-player-mini.audio-playing .wave-bar-mini:nth-child(2)` | `[animation-delay:0.2s]` |
| `audio-player-mini.audio-playing .wave-bar-mini:nth-child(3)` | `[animation-delay:0.4s]` |
| `audio-player-mini.audio-playing .wave-bar-mini:nth-child(4)` | `[animation-delay:0.15s]` |
| `audio-player-mini.audio-playing .wave-bar-mini:nth-child(5)` | `[animation-delay:0.3s]` |
| `btn-tool` | `bg-[var(--bg-surface)] border border-[var(--border-subtle)] text-[var(--text-secondary)] text-[11px] font-[500] px-[9px] py-[5px] rounded-[4px] cursor-pointer flex items-center gap-[5px] [transition:all_0.15s]` |
| `btn-tool:hover` | `hover:text-[var(--text-primary)] hover:border-[#d5d5d3] hover:bg-[var(--bg-surface-hover)]` |
| `btn-tool.danger:hover` | `hover:text-[var(--pastel-red-text)] hover:bg-[var(--pastel-red-bg)] hover:border-[var(--pastel-red-border)]` |
| `desktop-app-container@max-lg` | `max-lg:h-auto max-lg:min-h-screen max-lg:overflow-y-auto` |
| `desktop-workspace@max-lg` | `max-lg:!grid-cols-[1fr] max-lg:!overflow-y-visible max-lg:!pt-[24px] max-lg:!px-[20px] max-lg:!pb-[36px] max-lg:!gap-[20px]` |
| `window-card@max-lg` | `max-lg:!h-auto max-lg:!max-h-[none]` |
| `settings-panel@max-lg` | `max-lg:!max-h-[none] max-lg:!overflow-y-visible` |
| `history-list@max-lg` | `max-lg:!max-h-[none] max-lg:!overflow-y-visible` |
