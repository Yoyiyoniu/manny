# Spec Delta

## Purpose

Publicar el binario para que se pueda ejecutar sin compilar con `npx @yoyiyoniu/skills-manager` o `bunx @yoyiyoniu/skills-manager` en Linux x86_64 y aarch64, y automatizar cada release desde un tag de git.

## ADDED Requirements

### Requirement: Paquete npm con scope
El sistema SHALL publicarse en npm como `@yoyiyoniu/skills-manager`, con un único comando `skills-manager`, de modo que `npx @yoyiyoniu/skills-manager` y `bunx @yoyiyoniu/skills-manager` lo ejecuten sin indicar el nombre del binario. La versión del paquete SHALL ser la del crate.

#### Scenario: npx
- **WHEN** en Linux x86_64 con Node instalado se ejecuta `npx @yoyiyoniu/skills-manager --version`
- **THEN** se imprime `skills-manager <versión publicada>`

#### Scenario: bunx
- **WHEN** en Linux aarch64 con Bun instalado se ejecuta `bunx @yoyiyoniu/skills-manager --version`
- **THEN** se imprime `skills-manager <versión publicada>`

#### Scenario: Instalación global
- **WHEN** se ejecuta `npm install -g @yoyiyoniu/skills-manager`
- **THEN** el comando `skills-manager` queda en el PATH

### Requirement: Binarios Linux estáticos
Cada release SHALL incluir binarios para `x86_64-unknown-linux-musl` y `aarch64-unknown-linux-musl`, enlazados de forma estática y sin depender de la glibc del sistema.

#### Scenario: Distro sin glibc
- **WHEN** se ejecuta el binario x86_64 en Alpine Linux
- **THEN** funciona sin instalar bibliotecas extra

### Requirement: Plataforma no soportada
En macOS, Windows u otra arquitectura, la instalación o ejecución por npm SHALL fallar con un mensaje que nombre la plataforma no soportada, sin dejar un binario roto en el PATH.

#### Scenario: macOS
- **WHEN** se ejecuta `npx @yoyiyoniu/skills-manager` en macOS
- **THEN** el comando falla con un mensaje de plataforma no soportada

### Requirement: Release disparado por tag
Hacer push de un tag `vX.Y.Z` a `Yoyiyoniu/skills-manager` SHALL ejecutar en GitHub Actions la compilación de los dos targets, crear un GitHub Release `vX.Y.Z` con los archivos comprimidos y sus checksums, y publicar el paquete npm. Si `X.Y.Z` no coincide con la versión de `Cargo.toml`, el workflow SHALL fallar sin publicar nada. Un push sin tag o con otro patrón de tag no SHALL publicar nada.

#### Scenario: Tag válido
- **WHEN** `Cargo.toml` tiene `version = "0.2.0"` y se hace push del tag `v0.2.0`
- **THEN** existe el GitHub Release `v0.2.0` con los dos binarios y npm muestra `@yoyiyoniu/skills-manager@0.2.0`

#### Scenario: Versión desalineada
- **WHEN** `Cargo.toml` tiene `0.2.0` y se hace push del tag `v0.3.0`
- **THEN** el workflow falla y no se crea Release ni se publica en npm

### Requirement: Credenciales de publicación
La publicación en npm SHALL autenticarse solo con el secreto del repo `NPM_TOKEN`. Ningún token SHALL quedar escrito en archivos del repositorio.

#### Scenario: Secreto ausente
- **WHEN** se hace push de un tag y `NPM_TOKEN` no existe
- **THEN** el paso de publicación npm falla y el log lo indica

### Requirement: Sin licencia ni crates.io
El paquete npm SHALL declarar `"license": "UNLICENSED"` y el repo no SHALL incluir archivo de licencia. El crate no SHALL publicarse en crates.io: `Cargo.toml` lleva `publish = false`.

#### Scenario: cargo publish bloqueado
- **WHEN** se ejecuta `cargo publish`
- **THEN** cargo se niega a publicar porque `publish = false`
