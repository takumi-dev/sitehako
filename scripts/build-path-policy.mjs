// SiteOne's upstream binaries can contain Cargo registry paths from the
// same GitHub-hosted image. Never exempt SiteHako, a checkout, or a user home.
export function containsBuildPath(data, prefix, upstream) {
  const normalized = prefix.replaceAll('\\', '/')
  const registry = upstream && /^(?:\/Users\/runner|C:\/Users\/runneradmin)(?:\/\.cargo)?$/.test(normalized)
    ? normalized.replace(/\/\.cargo$/, '') + '/.cargo/registry/src/'
    : null
  for (const encoding of ['utf8', 'utf16le']) {
    const needle = Buffer.from(prefix, encoding)
    const allowed = registry && Buffer.from(prefix.includes('\\') ? registry.replaceAll('/', '\\') : registry, encoding)
    let offset = data.indexOf(needle)
    while (offset >= 0) {
      if (!allowed || !data.subarray(offset, offset + allowed.length).equals(allowed)) return true
      offset = data.indexOf(needle, offset + needle.length)
    }
  }
  return false
}
