// Ease (spec 77): a dress made wider at the hips from its settings, its new
// outline previewed; one level at a time.

import 'dart:convert';
import 'dart:io';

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

  testWidgets('a dress gets more room at the hips', (tester) async {
    final dir = Directory.systemTemp.createTempSync('r3d').path;
    final store = ProjectStore(projectsDir: dir, libraryDir: dir);
    File('$dir/tour-seen').createSync();
    File('$dir/region.json')
        .writeAsStringSync('{"sizes": "eu", "units": "metric"}');
    final engine = Engine.open(
      path: await store.create(name: 'Dress', body: store.standardBody()),
    );
    dynamic run(Map<String, Object?> q) =>
        jsonDecode(engine.run(stepJson: jsonEncode(q)));
    run({'type': 'template.apply', 'template': 'dress'});
    double ease(String at) {
      final read = run({'type': 'garment.ease', 'garment': 'garment:1'});
      for (final level in read['levels'] as List) {
        if (level['at'] == at) return (level['ease_mm'] as num).toDouble();
      }
      throw StateError('no $at');
    }

    final (hips, waist) = (ease('hips'), ease('waist'));

    await tester.pumpWidget(Rustle3dApp(store: store, engine: engine));
    Future<void> frames([int n = 12]) async {
      for (var i = 0; i < n; i++) {
        await tester.pump(const Duration(milliseconds: 40));
      }
    }

    for (var i = 0; i < 400; i++) {
      await frames(1);
      if (find.byType(ModalBarrier).evaluate().isEmpty) break;
    }
    await frames(5);
    await tester.tap(find.byKey(const ValueKey('garmentLine:garment:1')));
    await frames(5);
    await tester.tap(find.byKey(const Key('garment-ease')));
    await frames(5);
    final apply = find.byKey(const Key('ease-apply'));
    bool canApply() => tester.widget<FilledButton>(apply).onPressed != null;
    final field = find.descendant(
      of: find.byKey(const Key('ease-hips')),
      matching: find.byType(TextField),
    );
    expect(canApply(), isFalse);

    // Four centimetres more; nothing changes before Apply.
    await tester.tap(field);
    await frames(3);
    expect(find.byKey(const Key('ease-seams')), findsOneWidget);
    await tester.enterText(field, '${(hips + 40) / 10}');
    await frames(5);
    expect(canApply(), isTrue);
    expect(find.byKey(const Key('ease-problem')), findsNothing);
    expect(ease('hips'), hips);

    // Another level starts again: the hips are back as they were.
    final waistField = find.descendant(
      of: find.byKey(const Key('ease-waist')),
      matching: find.byType(TextField),
    );
    await tester.tap(waistField);
    await frames(3);
    expect(canApply(), isFalse);

    await tester.tap(field);
    await tester.enterText(field, '${(hips + 40) / 10}');
    await frames(5);
    await tester.tap(apply);
    await frames();
    expect(find.byKey(const Key('ease-apply')), findsNothing);
    expect(ease('hips'), closeTo(hips + 40, 1));
    expect(ease('waist'), closeTo(waist, 1));
    run({'type': 'history.undo'});
    expect(ease('hips'), hips);
  });
}
