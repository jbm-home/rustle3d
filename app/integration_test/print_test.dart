// Prints (spec 25): the garment's card offers the built-in prints and an
// image; picking stripes puts them on the garment, the repeat can be
// typed, and None takes them off.

import 'dart:convert';
import 'dart:io';

import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:rustle3d/main.dart';
import 'package:rustle3d/src/projects.dart';
import 'package:rustle3d/src/rust/api/engine.dart';
import 'package:rustle3d/src/rust/frb_generated.dart';

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(() async => await RustLib.init());

  testWidgets('stripes on the shirt, their repeat, then none', (tester) async {
    final dir = Directory.systemTemp.createTempSync('r3d').path;
    final store = ProjectStore(projectsDir: dir, libraryDir: dir);
    File('$dir/tour-seen').createSync();
    final engine = Engine.open(
      path: await store.create(name: 'Shirt', body: store.standardBody()),
    );
    engine.run(
      stepJson: jsonEncode({'type': 'template.apply', 'template': 'shirt'}),
    );

    await tester.pumpWidget(Rustle3dApp(store: store, engine: engine));
    Future<void> frames([int n = 12]) async {
      for (var i = 0; i < n; i++) {
        await tester.pump(const Duration(milliseconds: 40));
      }
    }

    Future<void> idle() async {
      for (var i = 0; i < 600; i++) {
        await frames(1);
        if (find.byType(ModalBarrier).evaluate().isEmpty) break;
      }
      await frames(5);
    }

    Map<String, dynamic> garment() {
      final summary = jsonDecode(
        engine.run(stepJson: '{"type": "project.summary"}'),
      ) as Map<String, dynamic>;
      return (summary['garments'] as List).first as Map<String, dynamic>;
    }

    await idle();

    // The built-ins are drawn in the garment's colour for the swatches.
    final id = garment()['id'] as String;
    expect(engine.printPreview(garment: id, builtin: 'stripes'), isNotEmpty);
    expect(engine.printPreview(garment: id), isEmpty);

    // The garment picked in the list shows its settings.
    await tester.tap(find.byKey(const ValueKey('garmentLine:garment:1')));
    await frames();
    await tester.tap(find.byKey(const ValueKey('tab_look')));
    await frames();
    // Stripes from there.
    final stripes = find.byKey(const ValueKey('print-stripes'));
    await tester.ensureVisible(stripes);
    await frames();
    await tester.tap(stripes);
    await frames();
    var print = garment()['print'] as Map<String, dynamic>;
    expect(print['source'], {'builtin': 'stripes'});
    expect(print['width_mm'], 20.0);
    expect(engine.printPreview(garment: id), isNotEmpty);

    // A wider repeat, typed in centimetres.
    final width = find.byKey(const ValueKey('print-width'));
    await tester.ensureVisible(width);
    await frames();
    await tester.enterText(width, '3');
    await tester.testTextInput.receiveAction(TextInputAction.done);
    await frames();
    print = garment()['print'] as Map<String, dynamic>;
    expect(print['width_mm'], 30.0);
    expect(print['source'], {'builtin': 'stripes'});

    // The stripes run on from piece to piece, and the places where they do
    // not are named.
    final match = find.byKey(const ValueKey('print-match'));
    await tester.ensureVisible(match);
    await frames();
    expect(find.byKey(const ValueKey('print-match-said')), findsNothing);
    await tester.tap(match);
    await frames();
    final check = jsonDecode(
      engine.run(stepJson: '{"type": "print.check"}'),
    ) as Map<String, dynamic>;
    final matched = (check['seams'] as List).where((s) => s['matched'] == true);
    expect(matched, isNotEmpty);
    for (final s in matched) {
      expect((s['across_mm'] as num).abs(), lessThan(0.5));
    }
    expect(find.byKey(const ValueKey('print-match-said')), findsOneWidget);

    // No print again.
    final none = find.byKey(const ValueKey('print-none'));
    await tester.ensureVisible(none);
    await frames();
    await tester.tap(none);
    await frames();
    expect(garment()['print'], isNull);

    // A lace shows its motif there instead, of a size to set.
    await tester.tap(find.byKey(const ValueKey('tab_fabric')));
    await frames();
    await tester.tap(find.byKey(const Key('fabric')));
    await frames();
    final tile = find.byKey(const Key('fabric_lace'));
    await tester.ensureVisible(tile);
    await frames();
    await tester.tap(tile);
    await frames();
    await tester.tap(find.byKey(const ValueKey('tab_look')));
    await frames();
    expect(none, findsNothing);
    expect(stripes, findsNothing);
    expect(find.byKey(const ValueKey('print-floral')), findsOneWidget);
    expect(engine.printPreview(garment: id), isNotEmpty);
    await tester.ensureVisible(width);
    await frames();
    await tester.enterText(width, '6');
    await tester.testTextInput.receiveAction(TextInputAction.done);
    await frames();
    final lace = garment()['lace'] as Map<String, dynamic>;
    expect(lace['source'], {'builtin': 'floral'});
    expect(lace['width_mm'], 60.0);
  });
}
