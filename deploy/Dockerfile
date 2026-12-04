FROM debian:bookworm-slim
RUN groupadd -r ultiwa && useradd -r -g ultiwa -d /srv/ultiwa ultiwa
WORKDIR /srv/ultiwa
COPY dist/ultiwa-linux-x86_64.tar.gz /tmp/ultiwa.tar.gz
RUN tar -xzf /tmp/ultiwa.tar.gz -C /srv/ultiwa && rm /tmp/ultiwa.tar.gz && chown -R ultiwa:ultiwa /srv/ultiwa
USER ultiwa
EXPOSE 8000
CMD ["./ultiwa"]
