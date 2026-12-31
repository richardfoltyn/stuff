#!/usr/bin/env bash
set -euo pipefail

kind="${1}"
package="/packages/${2}"
version="${3}"
arch="${4}"
licenses="${5}"

if [[ "${kind}" == rpm ]]; then
    dnf install -y "${package}"
    [[ "$(rpm -q --qf '%{VERSION}-%{RELEASE} %{ARCH}' stuff)" == "${version}-1 ${arch}" ]]
else
    apt-get update
    # Ubuntu's container image excludes documentation unless explicitly included.
    apt-get install -y -o "DPkg::Options::=--path-include=${licenses}/*" "${package}"
    [[ "$(dpkg-query -W -f='${Version} ${Architecture}' stuff)" == "${version}-1 ${arch}" ]]
fi

[[ "$(stuff --version)" == "stuff ${version}" ]]
[[ "$(stat -c %a /usr/bin/stuff)" == 755 ]]
for file in stuff LICENSE.txt THIRD-PARTY-LICENSES.txt; do
    path="${licenses}/${file}"
    if [[ "${file}" == stuff ]]; then
        path=/usr/bin/stuff
    fi
    digest="$(sha256sum "/expected/${file}")"
    echo "${digest%% *}  ${path}" | sha256sum --check
done

printf 'if 1 {\ndisplay 1\n}\n' > example.do
stuff format example.do
[[ "$(cat example.do)" == $'if 1 {\n    display 1\n}' ]]
stuff check example.do

if [[ "${kind}" == rpm ]]; then
    dnf remove -y stuff
else
    apt-get remove -y stuff
fi
[[ ! -e /usr/bin/stuff && ! -e "${licenses}/LICENSE.txt" && ! -e "${licenses}/THIRD-PARTY-LICENSES.txt" ]]
