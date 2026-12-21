// Contrast fabrics (spec 65): several pieces in a new fabric, its colour and
// print apart from the garment's, one piece back, then the fabric removed.

import 'dart:convert';
import 'dart:io';

import 'package:flutter/services.dart' show LogicalKeyboardKey;
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:rustle3d/main.dart';
import 'package:rustle3d/src/projects.dart';
import 'package:rustle3d/src/rust/api/engine.dart';
import 'package:rustle3d/src/rust/frb_generated.dart';

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(() async => await RustLib.init());

  testWidgets('a collar and cuffs in another fabric', (tester) async {
    final dir = Directory.systemTemp.createTempSync('r3d').path;
    final store = ProjectStore(projectsDir: dir, libraryDir: dir);
    File('$dir/tour-seen').createSync();
    final engine = Engine.open(
      path: await store.create(name: 'Shirt', body: store.standardBody()),
    );
    dynamic run(Map<String, Object?> step) =>
        jsonDecode(engine.run(stepJson: jsonEncode(step)));
    run({'type': 'template.apply', 'template': 'shirt'});

    await tester.pumpWidget(Rustle3dApp(store: store, engine: engine));
    Future<void> frames([int n = 12]) async {
      for (var i = 0; i < n; i++) {
        await tester.pump(const Duration(milliseconds: 40));
      }
    }

    for (var i = 0; i < 600; i++) {
      await frames(1);
      if (find.byType(ModalBarrier).evaluate().isEmpty) break;
    }
    await frames(5);

    Map<String, dynamic> garment() =>
        (run({'type': 'project.summary'})['garments'] as List).first
            as Map<String, dynamic>;
    List<Map<String, dynamic>> pieces(String part) => [
      for (final x in run({'type': 'panel.list'}) as List)
        if ((x['name'] as String).toLowerCase().contains(part))
          x as Map<String, dynamic>,
    ];
    Future<void> tap(String key) async {
      final f = find.byKey(ValueKey(key));
      await tester.ensureVisible(f);
      await frames();
      await tester.tap(f);
      await frames();
    }

    // The collar and the cuffs, picked in the list, in a new fabric.
    await tap('garmentFold:garment:1');
    final picked = [...pieces('collar'), ...pieces('cuff')];
    final others = pieces('front');
    await tap('pieceLine:${picked.first['id']}');
    final key = Platform.isMacOS
        ? LogicalKeyboardKey.metaLeft
        : LogicalKeyboardKey.controlLeft;
    await tester.sendKeyDownEvent(key);
    for (final x in picked.skip(1)) {
      await tap('pieceLine:${x['id']}');
    }
    await tester.sendKeyUpEvent(key);
    await tap('tab_fabric');
    await tap('piece-cloth-new');
    final cloth = (garment()['contrasts'] as List).single as Map;
    for (final x in [...pieces('collar'), ...pieces('cuff')]) {
      expect(x['cloth'], cloth['id']);
    }
    expect(others.every((x) => x['cloth'] == null), isTrue);

    // Its colour is the contrast's alone.
    await tap('colour-open');
    await tap('colour-navy');
    expect((garment()['contrasts'] as List).single['color'], '#1F2A4A');
    expect(garment()['color'], isNull);

    // The garment's tabs set one fabric or the other.
    await tap('garmentLine:garment:1');
    await tap('tab_look');
    await tap('cloth-${cloth['id']}');
    await tap('print-dots');
    expect((garment()['contrasts'] as List).single['print'], isNotNull);
    expect(garment()['print'], isNull);
    await tap('cloth-main');
    await tap('print-stripes');
    expect(garment()['print'], isNotNull);
    await tap('tab_buying');
    await tap('cloth-${cloth['id']}');

    // One piece goes back to the main fabric; then the fabric is removed.
    final cuff = pieces('cuff').first['id'];
    await tap('pieceLine:$cuff');
    await tap('tab_fabric');
    await tap('piece-cloth-main');
    expect(pieces('cuff').first['cloth'], isNull);
    await tap('pieceLine:${pieces('collar').first['id']}');
    await tap('cloth-remove');
    expect(garment()['contrasts'], isEmpty);
    expect(pieces('collar').first['cloth'], isNull);
  });
}
