'use client';

import { useEffect, useRef } from 'react';

import { Icon } from '@/features/design-system/icons';

import type { AdminCopy } from '../copy';
import { fill } from '../copy';
import { type Problem, problemTarget } from '../publish';

/**
 * §6 / C9: error Alert at the top of the publish panel, focused and announced when it appears:
 * "Publishing refused: 3 problems", then one link per problem that moves focus to its field.
 */
export function ValidationSummary({
  problems,
  t,
  formId,
}: {
  problems: Problem[];
  t: AdminCopy;
  formId: string;
}) {
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (problems.length) box.current?.focus();
  }, [problems]);
  if (problems.length === 0) return null;
  return (
    <div ref={box} tabIndex={-1} role="alert" className="ws-alert error adm-summary">
      <Icon name="Failed" />
      <div>
        <p>
          {problems.length === 1
            ? t.publishRefusedOne
            : fill(t.publishRefused, { n: problems.length })}
        </p>
        <ul>
          {problems.map((p) => (
            <li key={p.id}>
              <a
                className="ws-link"
                href={`#${p.fieldId}`}
                onClick={(e) => {
                  e.preventDefault();
                  const id = problemTarget(p, (x) => !!document.getElementById(x), formId);
                  const el = document.getElementById(id);
                  el?.scrollIntoView?.({ block: 'center' });
                  el?.focus();
                }}
              >
                {p.message}
              </a>
            </li>
          ))}
        </ul>
      </div>
    </div>
  );
}
