FROM node:22-alpine AS assets
WORKDIR /ui
RUN npm install tailwindcss@3.4.17 alpinejs@3.14.9
COPY views views
COPY css css
COPY js js
RUN npx tailwindcss -i css/app.css -o style.css --content './views/**/*.html,./js/**/*.js' --minify

FROM nginx:alpine
COPY default.conf /etc/nginx/conf.d/default.conf
COPY routes.conf /etc/nginx/routes.conf
WORKDIR /usr/share/nginx/html
COPY --from=assets /ui/style.css .
COPY --from=assets /ui/node_modules/alpinejs/dist/cdn.min.js alpine.js
COPY views/ views/
COPY js/ js/
