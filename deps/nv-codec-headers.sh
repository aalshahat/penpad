#!/usr/bin/env bash

set -ex

cd nv-codec-headers
${MAKE:-make} PREFIX=../dist
${MAKE:-make} install PREFIX=../dist
