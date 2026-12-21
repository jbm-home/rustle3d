// The garment's colour (spec 65): a ready colour, a drag in the shades as
// one undo step, a typed code, then the fabric's own colour.

import 'dart:convert';
import 'dart:io';

import 'package:flutter/gestures.dart' show PointerDeviceKind;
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

  testWidgets('a colour picked, dragged, typed, then the fabric\'s', (
    tester,
  ) async {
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

    String? colour() =>
        ((run({'type': 'project.summary'})['garments'] as List).first
                as Map)['color']
            as String?;
    int steps() => run({'type': 'history.list'})['at'] as int;
    Future<Finder> shown(String key) async {
      final f = find.byKey(ValueKey(key));
      await tester.ensureVisible(f);
      await frames();
      return f;
    }

    Future<void> tap(String key) async {
      await tester.tap(await shown(key));
      await frames();
    }

    await tap('garmentLine:garment:1');
    await tap('tab_look');
    await tap('colour-open');
    final start = steps();
    await tap('colour-navy');
    expect(colour(), '#1F2A4A');
    expect(steps(), start + 1);

    final field = tester.getTopLeft(await shown('colour-shade'));
    final drag = await tester.startGesture(
      field + const Offset(20, 20),
      kind: PointerDeviceKind.mouse,
    );
    for (var i = 0; i < 5; i++) {
      await drag.moveBy(const Offset(10, 5));
      await frames(1);
    }
    expect(colour(), isNot('#1F2A4A'));
    await drag.up();
    await frames();
    expect(steps(), start + 2);

    await tester.enterText(await shown('colour-code'), '9cc4e8');
    await tester.testTextInput.receiveAction(TextInputAction.done);
    await frames();
    expect(colour(), '#9CC4E8');
    expect(steps(), start + 3);

    await tap('colour-fabric');
    expect(colour(), isNull);
  });
}
