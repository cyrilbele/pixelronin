#!/bin/sh
# Cargo uses this wrapper only for workspace crates. Dependency and build-script code is outside the product.
case " $* " in
  *" --crate-name build_script_build "*) exec "$@" ;;
esac
exec "$@" -C instrument-coverage -C codegen-units=1
