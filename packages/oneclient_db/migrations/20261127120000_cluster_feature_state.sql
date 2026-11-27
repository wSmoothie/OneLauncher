CREATE TABLE cluster_feature_state (
    cluster_id INTEGER PRIMARY KEY REFERENCES clusters(id) ON DELETE CASCADE,
    java_before TEXT,
    java_set TEXT,
    java_profile TEXT,
    loader_before INTEGER,
    loader_version_before TEXT,
    loader_set INTEGER,
    stage_before INTEGER,
    phase TEXT NOT NULL DEFAULT 'enabling'
);

CREATE TABLE cluster_feature_existing_artifacts (
    cluster_id INTEGER NOT NULL REFERENCES cluster_feature_state(cluster_id) ON DELETE CASCADE,
    hash TEXT NOT NULL,
    enabled INTEGER NOT NULL,
    PRIMARY KEY (cluster_id, hash)
);

CREATE TABLE cluster_feature_displaced_packages (
    cluster_id INTEGER NOT NULL REFERENCES cluster_feature_state(cluster_id) ON DELETE CASCADE,
    bundle_name TEXT NOT NULL,
    package_id TEXT NOT NULL,
    previous_override TEXT,
    PRIMARY KEY (cluster_id, bundle_name, package_id)
);

CREATE TABLE cluster_feature_bundle_names (
    cluster_id INTEGER NOT NULL REFERENCES cluster_feature_state(cluster_id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    PRIMARY KEY (cluster_id, name)
);
