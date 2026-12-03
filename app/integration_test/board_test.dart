// The board's bottom-left buttons: Show every piece brings the pattern
// back into view after a zoom; Arrange lays the pieces out in a shape,
// one undo step.

import 'dart:convert';
import 'dart:io';

import 'package:material_ui/material_ui.dart' show ModalBarrier, ValueKey;
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:rustle3d/main.dart';
import 'package:rustle3d/src/projects.dart';
import 'package:rustle3d/src/rust/api/engine.dart';
import 'package:rustle3d/src/rust/frb_generated.dart';

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(() async => await RustLib.init());

  testWidgets('show every piece, then arrange them on an A4 page', (
    tester,
  ) async {
    final dir = Directory.systemTemp.createTempSync('r3d').path;
    final engine = Engine.open(path: '$dir/Tee.r3d');
    engine.run(
      stepJson: jsonEncode({'type': 'template.apply', 'template': 't_shirt'}),
    );
    File('$dir/tour-seen').createSync();
    await tester.pumpWidget(
      Rustle3dApp(
        store: ProjectStore(projectsDir: dir, libraryDir: dir),
        engine: engine,
      ),
    );
    Future<void> settle() async {
      for (var i = 0; i < 10; i++) {
        await tester.pump(const Duration(milliseconds: 50));
      }
    }

    for (
      var i = 0;
      i < 400 && find.byType(ModalBarrier).evaluate().isNotEmpty;
      i++
    ) {
      await tester.pump(const Duration(milliseconds: 50));
    }
    await settle();

    // The board's view: the one that maps pattern points.
    final id = [
      for (var v = 0; v < 8; v++)
        if (engine.toView(view: v, xMm: 0, yMm: 0) != null) v,
    ].first;
    List<double> at() => engine.toView(view: id, xMm: 100, yMm: 100)!;

    // Zoomed in, then fitted again: as the pattern first showed.
    final fitted = at();
    engine.zoom(view: id, x: 50, y: 50, amount: 3);
    await settle();
    expect(at()[0], isNot(closeTo(fitted[0], 1)));
    await tester.tap(find.byKey(const ValueKey('fitBoard')));
    await settle();
    expect(at()[0], closeTo(fitted[0], 1e-6));
    expect(at()[1], closeTo(fitted[1], 1e-6));

    // The pieces stand side by side; arranged for an A4 page's shape,
    // portrait, they fit a smaller one.
    (double, double) extent() {
      final panels = jsonDecode(engine.run(stepJson: '{"type":"panel.list"}'));
      final boxes = [for (final p in panels as List) p['bbox']];
      double edge(String end, int axis, bool most) => boxes
          .map((b) => (b[end][axis] as num).toDouble())
          .reduce((a, b) => (a > b) == most ? a : b);
      return (
        edge('max', 0, true) - edge('min', 0, false),
        edge('max', 1, true) - edge('min', 1, false),
      );
    }

    double page(double w, double h) {
      const aspect = 210 / 297;
      final pageW = w > h * aspect ? w : h * aspect;
      return pageW * pageW / aspect;
    }

    final (wide, high) = extent();
    expect(wide, greaterThan(high));
    await tester.tap(find.byKey(const ValueKey('arrangeBoard')));
    await settle();
    await tester.tap(find.text("In an A4 page's shape, portrait"));
    await settle();
    final (w, h) = extent();
    expect(page(w, h), lessThan(page(wide, high) * 0.8));

    // One step: undone at once.
    engine.run(stepJson: '{"type":"history.undo"}');
    final (w0, h0) = extent();
    expect(w0, closeTo(wide, 1e-6));
    expect(h0, closeTo(high, 1e-6));
  });
}
