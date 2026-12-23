# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## Unreleased

## 1.1.0

### Added

- Display the number of available extensions and releases, and the date of the last synchronization (last attempt and last success) on the web interface.
- Configure maximum parallel downloads for extensions and releases using newly-added `max_parallel_releases_downloads` & `max_parallel_extensions_downloads` `[sync]` configuration fields

## 1.0.0

### Added

- First production-ready release.
- Split releases endpoints from main router 

## 0.1.0

### Added

- Zed release synchronization.
- Zed changelog synchronization.
- Zed extension synchronization.
- Search, update and download extension.
- Zed installation support.
- Zed self update support.
- Mirror pruning.
