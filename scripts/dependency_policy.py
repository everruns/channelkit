"""Check SQL reachability from library roots, including optional/test dependencies.

Cargo.lock records package identities for every resolved feature. Unpublished host
examples may use SQL; a published library or its dependency subtree may not.
"""
DATABASE_PACKAGES = {'sqlx', 'diesel', 'rusqlite', 'sea-orm', 'tokio-postgres', 'mongodb', 'libsqlite3-sys', 'sqlite', 'sqlite3-sys', 'postgres', 'sqlite-wasm-rs', 'rsqlite-vfs'}

def database_dependencies(packages, roots):
    by_name = {}
    for package in packages:
        by_name.setdefault(package['name'], []).append(package)
    for root in roots:
        if root not in by_name:
            raise ValueError(f'missing library root: {root}')
    visited = set()
    denied = set()
    pending = [package for name in roots for package in by_name[name]]
    while pending:
        package = pending.pop()
        identity = package['name'], package['version']
        if identity in visited:
            continue
        visited.add(identity)
        if package['name'] in DATABASE_PACKAGES or package['name'].startswith('sqlx-'):
            denied.add(package['name'])
        for dependency in package.get('dependencies', []):
            parts = dependency.split()
            candidates = by_name.get(parts[0], [])
            if len(parts) > 1:
                candidates = [candidate for candidate in candidates if candidate['version'] == parts[1]]
            if not candidates:
                raise ValueError(f'unresolved locked dependency: {dependency}')
            pending.extend(candidates)
    return denied
