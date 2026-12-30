import type { ReactNode } from 'react';

import { Icon } from '@/features/design-system/icons';

import { type AdminCopy, fill } from '../copy';
import { canReorder, filterHref, moveFocusTarget } from '../table';

export type Column<R> = {
  key: string;
  header: string;
  /** The title column renders the row title as a link. */
  render: (row: R) => ReactNode;
  className?: string;
};

export type Filter = { key: string; label: string; count?: number; value: string | null };

/**
 * §6.5: semantic table with a caption, a link title column, filter links with counts, optional
 * order column (Move up/down are form posts), a Pager and stacked rows below 48rem.
 */
export function DataTable<R extends { id: string }>({
  caption,
  t,
  columns,
  rows,
  rowName,
  filters,
  filterKey = 'state',
  base,
  query,
  order,
  rowActions,
  newerHref,
  olderHref,
  empty,
  emptyFiltered,
  moved,
}: {
  caption: string;
  t: AdminCopy;
  columns: Column<R>[];
  rows: R[];
  rowName: (row: R) => string;
  filters?: Filter[];
  filterKey?: string;
  base: string;
  query: Record<string, string | undefined>;
  /** Move up/down: the form action and CSRF token; the row id and direction are hidden fields. */
  order?: { action: string | ((fd: FormData) => void | Promise<void>); csrf: string };
  rowActions?: (row: R) => ReactNode;
  newerHref?: string | null;
  olderHref?: string | null;
  /** Shown when the list is empty without filters. */
  empty: ReactNode;
  /** Shown when a filter matches nothing; defaults to a plain note with a "Show all" link. */
  emptyFiltered?: ReactNode;
  /** Set from the move action's redirect (`?moved={id}&dir=up|down`): announce and keep focus. */
  moved?: { id: string; dir: 'up' | 'down' };
}) {
  const ordering = order && canReorder(query);
  const filtered = !canReorder(query);
  const movedRow = moved ? rows.findIndex((r) => r.id === moved.id) : -1;
  if (rows.length === 0 && !filters) return <>{empty}</>;
  return (
    <div className="adm-table-wrap">
      {filters && (
        <nav className="adm-filters" aria-label={t.filters}>
          {filters.map((f) => {
            const current = (query[filterKey] ?? null) === f.value;
            return (
              <a
                key={f.label}
                className="ws-link adm-filter"
                href={filterHref(base, query, filterKey, f.value)}
                aria-current={current ? 'true' : undefined}
              >
                {f.label}
                {f.count !== undefined && <span className="adm-count"> {f.count}</span>}
              </a>
            );
          })}
        </nav>
      )}
      {order && !ordering && <p className="ws-hint">{t.reorderOnlyUnfiltered}</p>}
      {moved && movedRow >= 0 && (
        <p role="status" className="adm-sr">
          {fill(t.moved, {
            name: rowName(rows[movedRow] as R),
            n: movedRow + 1,
            total: rows.length,
          })}
        </p>
      )}
      {rows.length === 0 ? (
        filtered ? (
          (emptyFiltered ?? (
            <p className="ws-hint">
              {t.filteredEmpty}{' '}
              <a className="ws-link" href={filterHref(base, query, filterKey, null)}>
                {t.showAll}
              </a>
            </p>
          ))
        ) : (
          empty
        )
      ) : (
        <table className="adm-table">
          <caption className="adm-sr">{caption}</caption>
          <thead>
            <tr>
              {ordering && <th scope="col">{t.orderCol}</th>}
              {columns.map((c) => (
                <th key={c.key} scope="col" className={c.className}>
                  {c.header}
                </th>
              ))}
              {(ordering || rowActions) && <th scope="col">{t.actionsCol}</th>}
            </tr>
          </thead>
          <tbody>
            {rows.map((row, i) => (
              <tr key={row.id}>
                {ordering && (
                  <td className="adm-grip">
                    {/* No drag handle until a drag enhancement exists (C6): the position only. */}
                    <span className="adm-cell">{i + 1}</span>
                  </td>
                )}
                {columns.map((c) => (
                  <td key={c.key} data-label={c.header} className={c.className}>
                    {c.render(row)}
                  </td>
                ))}
                {(ordering || rowActions) && (
                  <td className="adm-actions">
                    <div className="adm-cell">
                      {ordering && (
                        <form action={order.action} method="post" className="adm-move">
                          <input type="hidden" name="csrf" value={order.csrf} />
                          <input type="hidden" name="id" value={row.id} />
                          <button
                            className="ws-btn secondary adm-icon-btn"
                            name="direction"
                            value="up"
                            disabled={i === 0}
                            autoFocus={
                              moved?.id === row.id &&
                              moveFocusTarget(moved.dir, i, rows.length) === 'up'
                                ? true
                                : undefined
                            }
                            aria-label={t.moveUpNamed.replace('{name}', rowName(row))}
                          >
                            <Icon name="MoveUp" />
                          </button>
                          <button
                            className="ws-btn secondary adm-icon-btn"
                            name="direction"
                            value="down"
                            disabled={i === rows.length - 1}
                            autoFocus={
                              moved?.id === row.id &&
                              moveFocusTarget(moved.dir, i, rows.length) === 'down'
                                ? true
                                : undefined
                            }
                            aria-label={t.moveDownNamed.replace('{name}', rowName(row))}
                          >
                            <Icon name="MoveDown" />
                          </button>
                        </form>
                      )}
                      {rowActions && (
                        <>
                          <div className="adm-actions-inline">{rowActions(row)}</div>
                          <details className="adm-more">
                            <summary
                              className="ws-btn secondary adm-icon-btn"
                              aria-label={t.moreActions.replace('{name}', rowName(row))}
                            >
                              <Icon name="More" />
                            </summary>
                            <div className="adm-more-panel">{rowActions(row)}</div>
                          </details>
                        </>
                      )}
                    </div>
                  </td>
                )}
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {(newerHref || olderHref) && (
        <nav className="ws-pager" aria-label={caption}>
          {newerHref ? (
            <a className="ws-btn secondary" href={newerHref}>
              {t.newer}
            </a>
          ) : (
            <span />
          )}
          {olderHref && (
            <a className="ws-btn secondary" href={olderHref}>
              {t.older}
            </a>
          )}
        </nav>
      )}
    </div>
  );
}
