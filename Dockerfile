FROM python:3.15.2-alpine3.24
ENV PYTHONUNBUFFERED=1

RUN apk upgrade --no-cache && \
    apk add --no-cache \
        nmap \
        nmap-nselibs \
        iproute2

COPY requirements.txt .
RUN pip install --no-cache-dir -r requirements.txt && \
    pip uninstall -y setuptools wheel || true

WORKDIR /app
COPY . .
RUN mkdir -p /app/data
EXPOSE 5555
CMD ["sh", "-c", "python init_db.py && python app.py"]
