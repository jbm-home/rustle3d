// What the right panel keeps from one session to the next (spec 63): its
// width, its divider, and each project's unfolded garments.

import 'dart:convert';
import 'dart:io';

/// The panel's layout, in the library folder.
class PanelMemory {
  PanelMemory(this.libraryDir, {this.project}) {
    try {
      final json = jsonDecode(_file.readAsStringSync());
      if (json is! Map<String, Object?>) return;
      if (json['width'] case final num v) width = v.toDouble();
      if (json['list'] case final num v) list = v.toDouble();
      if (json['unfolded'] case final Map<String, Object?> all) {
        for (final MapEntry(:key, :value) in all.entries) {
          if (value is List) _unfolded[key] = [...value.whereType<String>()];
        }
      }
    } on FileSystemException {
      // Nothing kept yet.
    } on FormatException {
      // Unreadable: the panel as it comes.
    }
  }

  static const widthDefault = 300.0;
  static const widthMin = 264.0;
  static const widthMax = 420.0;

  /// Projects whose unfolded garments are kept, the last changed ones.
  static const _projects = 50;

  final String libraryDir;

  /// The open project's folder; none: its folding is not kept.
  final String? project;

  double _width = widthDefault;
  double get width => _width;
  set width(double v) => _width = v.clamp(widthMin, widthMax);

  /// The garments list's height; null: as tall as its lines.
  double? list;

  final _unfolded = <String, List<String>>{};

  /// The garments of the project that show their pieces.
  Set<String> get unfolded => {...?_unfolded[project]};
  set unfolded(Set<String> garments) {
    final project = this.project;
    if (project == null) return;
    // Last, as the one changed last.
    _unfolded.remove(project);
    if (garments.isNotEmpty) _unfolded[project] = [...garments];
    while (_unfolded.length > _projects) {
      _unfolded.remove(_unfolded.keys.first);
    }
  }

  File get _file => File('$libraryDir/panel.json');

  void save() {
    try {
      _file
        ..createSync(recursive: true)
        ..writeAsStringSync(
          jsonEncode({'width': _width, 'list': ?list, 'unfolded': _unfolded}),
        );
    } on FileSystemException {
      // Not remembered: the panel as it comes next time, nothing worse.
    }
  }
}
