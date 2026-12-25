#!/bin/bash
cd "$(dirname "$0")"
name="Kavra Local"
if security find-identity -p codesigning | grep -q "\"$name\""; then
    echo "The certificate is already in your keychain."
else
    desk=$(mktemp -d)
    trap 'rm -rf "$desk"' EXIT
    cat > "$desk/request" <<REQUEST
[req]
distinguished_name = who
x509_extensions = use
prompt = no
[who]
CN = $name
[use]
basicConstraints = critical,CA:false
keyUsage = critical,digitalSignature
extendedKeyUsage = critical,codeSigning
REQUEST
    pass=$(/usr/bin/openssl rand -hex 16)
    /usr/bin/openssl req -x509 -newkey rsa:2048 -nodes -days 3650 -config "$desk/request" -keyout "$desk/key" -out "$desk/cert" 2>/dev/null &&
        /usr/bin/openssl pkcs12 -export -keypbe PBE-SHA1-3DES -certpbe PBE-SHA1-3DES -macalg sha1 -name "$name" -inkey "$desk/key" -in "$desk/cert" -out "$desk/pack.p12" -passout "pass:$pass" &&
        security import "$desk/pack.p12" -k ~/Library/Keychains/login.keychain-db -f pkcs12 -P "$pass" -x -T /usr/bin/codesign || { echo "The certificate could not be added."; exit 1; }
fi
bash build.sh
