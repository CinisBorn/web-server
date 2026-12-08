FROM rust:1.100
WORKDIR /usr/app/server
COPY . .
RUN cargo install --path .
EXPOSE 7878
CMD [ "server" ]