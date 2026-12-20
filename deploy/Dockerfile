FROM debian:bookworm-slim
RUN groupadd -r wabotlearning && useradd -r -g wabotlearning -d /srv/wabotlearning wabotlearning
WORKDIR /srv/wabotlearning
COPY dist/wabotlearning-linux-x86_64.tar.gz /tmp/wabotlearning.tar.gz
RUN tar -xzf /tmp/wabotlearning.tar.gz -C /srv/wabotlearning && rm /tmp/wabotlearning.tar.gz && chown -R wabotlearning:wabotlearning /srv/wabotlearning
USER wabotlearning
EXPOSE 8000
CMD ["./wabotlearning"]
