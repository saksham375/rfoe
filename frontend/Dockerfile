# syntax=docker.io/docker/dockerfile:1
# Multi-stage build for rfoe-frontend.
#
# Stage 1: Build the Vite + React + TypeScript app
# Stage 2: Serve static assets with nginx

# ---------------------------------------------------------------
# Build stage
# ---------------------------------------------------------------
FROM node:22-alpine AS builder

WORKDIR /app

COPY package*.json ./
RUN npm ci

COPY . .
RUN npm run build

# ---------------------------------------------------------------
# Run stage
# ---------------------------------------------------------------
FROM nginx:alpine AS runner

COPY --from=builder /app/dist /usr/share/nginx/html

# Default nginx config that serves the SPA (falls back to index.html for client-side routing)
RUN echo 'server { \
    listen 80; \
    server_name _; \
    root /usr/share/nginx/html; \
    index index.html; \
    location / { try_files $uri $uri/ /index.html; } \
    location /api { proxy_pass http://rfoe-api:8080; } \
    location /v1 { proxy_pass http://rfoe-api:8080; } \
    location /api-docs { proxy_pass http://rfoe-api:8080; } \
    location /swagger-ui { proxy_pass http://rfoe-api:8080; } \
}' > /etc/nginx/conf.d/default.conf

EXPOSE 80

CMD ["nginx", "-g", "daemon off;"]
