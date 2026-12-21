# syntax=docker/dockerfile:1
# Web image (research R10). Build context: repository root, filtered by .dockerignore.
FROM node:24.24.0-bookworm-slim@sha256:115c0283a4266dd3efe6c0cd3841738842d8fd66fb8b4fd2eebbaee2ff7d27b8 AS build
ENV COREPACK_ENABLE_DOWNLOAD_PROMPT=0 NEXT_TELEMETRY_DISABLED=1 PNPM_HOME=/pnpm
RUN corepack enable
WORKDIR /repo
COPY package.json pnpm-lock.yaml pnpm-workspace.yaml .npmrc ./
COPY packages/api-client/package.json packages/api-client/
COPY apps/web/package.json apps/web/
RUN --mount=type=cache,id=pnpm-store,target=/pnpm/store \
    pnpm install --frozen-lockfile --filter web...
COPY packages/api-client packages/api-client
COPY apps/web apps/web
# Release images (make release-check) carry no fictional fixtures and no tests, and refuse to
# build unless published content passes the release content check (Feature 003 plan §2).
ARG CONTENT_RELEASE=0
ARG SITE_URL=
RUN if [ "$CONTENT_RELEASE" = 1 ]; then \
      rm -r apps/web/src/content/fixtures && mkdir apps/web/src/content/fixtures && \
      printf '%s\n' "import type { ContentSet } from '../model.ts';" \
        'export const fixtures: ContentSet | null = null;' > apps/web/src/content/fixtures/index.ts && \
      find apps/web/src -name '*.test.ts' -delete && \
      SITE_URL="$SITE_URL" pnpm --filter web content:check --release --no-git; \
    fi
RUN pnpm --filter web build

FROM node:24.24.0-bookworm-slim@sha256:115c0283a4266dd3efe6c0cd3841738842d8fd66fb8b4fd2eebbaee2ff7d27b8
ENV NODE_ENV=production NEXT_TELEMETRY_DISABLED=1 PORT=3000 HOSTNAME=0.0.0.0
WORKDIR /app
COPY --from=build --chown=node:node /repo/apps/web/.next/standalone ./
COPY --from=build --chown=node:node /repo/apps/web/.next/static ./apps/web/.next/static
COPY --from=build --chown=node:node /repo/apps/web/public ./apps/web/public
USER node
EXPOSE 3000
CMD ["node", "apps/web/server.js"]
