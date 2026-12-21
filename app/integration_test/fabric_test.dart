// The garment's fabric (spec 05): its button unfolds the fabrics by family,
// each with its picture; picking one dresses the garment in it and leaves
// the list open, to try another.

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

  testWidgets('fabrics are tried one after the other', (tester) async {
    final dir = Directory.systemTemp.createTempSync('r3d').path;
    final engine = Engine.open(path: '$dir/Skirt.r3d');
    engine.run(
      stepJson: jsonEncode({
        'type': 'template.apply',
        'template': 'a_line_skirt',
      }),
    );
    File('$dir/tour-seen').createSync();
    await tester.pumpWidget(
      Rustle3dApp(
        store: ProjectStore(projectsDir: dir, libraryDir: dir),
        engine: engine,
      ),
    );
    Future<void> frames([int n = 12]) async {
      for (var i = 0; i < n; i++) {
        await tester.pump(const Duration(milliseconds: 50));
      }
    }

    String fabric() =>
        ((jsonDecode(engine.run(stepJson: '{"type":"project.summary"}'))
                    as Map<String, dynamic>)['garments'][0]
                as Map<String, dynamic>)['fabric']
            as String;

    await frames(20);
    expect(fabric(), 'cotton');
    // The garment picked in the list shows its settings.
    await tester.tap(find.byKey(const ValueKey('garmentLine:garment:1')));
    await frames();
    final list = find.byKey(const Key('fabric-list'));
    expect(list, findsNothing);
    final button = find.byKey(const Key('fabric'));
    await tester.ensureVisible(button);
    await tester.pump();
    await tester.tap(button);
    await frames();
    expect(list, findsOneWidget);
    for (final f in Engine.fabrics()) {
      expect(find.byKey(Key('fabric_${f.id}')), findsOneWidget, reason: f.id);
    }
    for (final id in ['velvet', 'stretch_knit']) {
      final tile = find.byKey(Key('fabric_$id'));
      await tester.ensureVisible(tile);
      await tester.pump();
      await tester.tap(tile);
      await frames();
      expect(fabric(), id);
      expect(list, findsOneWidget);
    }

    await tester.ensureVisible(button);
    await tester.pump();
    await tester.tap(button);
    await frames();
    expect(list, findsNothing);
  });
}
