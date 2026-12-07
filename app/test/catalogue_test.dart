// Every catalogue translates every message of the English template
// (docs/architecture.md §7.7), and each language is offered in the menu.

import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:rustle3d/src/i18n.dart';

Set<String> keys(File arb) => {
  for (final k in (jsonDecode(arb.readAsStringSync()) as Map).keys)
    if (!(k as String).startsWith('@')) k,
};

void main() {
  final dir = Directory('lib/l10n');
  final template = keys(File('${dir.path}/app_en.arb'));
  final catalogues = [
    for (final f in dir.listSync().whereType<File>())
      if (f.path.endsWith('.arb')) f,
  ];

  test('every catalogue has every key of the template', () {
    for (final arb in catalogues) {
      final own = keys(arb);
      expect(template.difference(own), isEmpty, reason: arb.path);
      expect(own.difference(template), isEmpty, reason: arb.path);
    }
  });

  test('every catalogue is in the language menu', () {
    final offered = {for (final (code, _) in languages) code};
    final found = {
      for (final arb in catalogues)
        RegExp(r'app_(\w+)\.arb').firstMatch(arb.path)?[1],
    };
    expect(found, offered);
  });
}
