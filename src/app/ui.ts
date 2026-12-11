import { Component, input } from '@angular/core';
import { statuses } from './contracts';
@Component({selector:'status-badge',template:`<span class="badge" [attr.data-state]="value()">{{ label() }}</span>`})
export class StatusBadge {value=input.required<string>();label(){return statuses[this.value() as keyof typeof statuses]??this.value();}}

const icons = {
  mark: 'M3 3h7v7H3z M14 14h7v7h-7z M7 10v7h7 M10 7h7v7',
  inbox: 'M4 4h16v16H4z M4 13h5l2 3h2l2-3h5 M8 8h8',
  chart: 'M4 3v17h17 M9 15V9 M14 15V5 M19 15v-4',
  server: 'M4 3h16v7H4z M4 14h16v7H4z M7 6.5h.01 M7 17.5h.01 M11 6.5h6 M11 17.5h6 M12 10v4',
  history: 'M3 11a9 9 0 1 1 2.6 7 M3 4v7h7 M12 7v5l3 2',
  users: 'M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2 M9 3a4 4 0 1 0 0 8 4 4 0 0 0 0-8 M17 4a4 4 0 0 1 0 7 M22 21v-2a4 4 0 0 0-3-3.87',
  checklist: 'M9 5h11 M9 12h11 M9 19h11 M3 4l1 1 2-2 M3 11l1 1 2-2 M3 18l1 1 2-2',
  arrow: 'M4 12h16 M14 6l6 6-6 6', back: 'M20 12H4 M10 6l-6 6 6 6',
  plus: 'M12 5v14 M5 12h14', search: 'M10.5 3a7.5 7.5 0 1 0 0 15 7.5 7.5 0 0 0 0-15 M16 16l5 5',
  filter: 'M4 7h16 M4 17h16 M8 4v6 M16 14v6',
  download: 'M12 3v12 M7 10l5 5 5-5 M4 16v5h16v-5',
  refresh: 'M20 7a9 9 0 0 0-15-1L3 9 M3 3v6h6 M4 17a9 9 0 0 0 15 1l2-3 M21 21v-6h-6',
  logout: 'M9 4H4v16h5 M10 12h11 M17 8l4 4-4 4',
  file: 'M14 3H5v18h14V8z M14 3v5h5 M8 12h8 M8 16h5',
  clock: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18 M12 7v5l3 2',
  check: 'M5 12l4 4L19 6', lock: 'M6 10h12v11H6z M8 10V6a4 4 0 0 1 8 0v4 M12 14v3', close: 'M6 6l12 12 M6 18L18 6',
} as const;
@Component({selector:'app-icon',host:{'aria-hidden':'true'},template:`<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" focusable="false"><path [attr.d]="paths[name()]" /></svg>`})
export class Icon {name=input.required<keyof typeof icons>();paths=icons;}
