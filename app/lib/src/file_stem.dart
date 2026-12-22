// The name a file is offered under in a save dialog.

/// [name] (a project's or a pattern's, which may come from someone else) as
/// a file name without its extension: no folder in it, no character a
/// system refuses, and something left.
String fileStem(String name) {
  final clean = name
      .replaceAll(RegExp(r'[\x00-\x1f<>:"/\\|?*]'), '_')
      .replaceAll(RegExp(r'^[. ]+|[. ]+$'), '');
  return clean.isEmpty ? 'Rustle3D' : clean;
}
