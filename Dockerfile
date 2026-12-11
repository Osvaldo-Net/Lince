FROM python:3.15.2-alpine3.24
ENV PYTHONUNBUFFERED=1

# Se quita "sqlite" (el CLI) si no lo usas; sqlite-libs ya viene con Python
RUN apk upgrade --no-cache && \
    apk add --no-cache \
        nmap \
        nmap-nselibs \
        iproute2

COPY requirements.txt .
RUN pip install --no-cache-dir --upgrade pip "setuptools>=78.1.1" && \
    pip install --no-cache-dir -r requirements.txt

WORKDIR /app
COPY . .
RUN mkdir -p /app/data
EXPOSE 5555
CMD ["sh", "-c", "python init_db.py && python app.py"]
