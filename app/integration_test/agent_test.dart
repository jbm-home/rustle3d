// Attached agents: allowed from the Agents dialog (which shows how to add
// the server, or saves an extension), an agent connects with the token, its change shows at once;
// the user disconnects it.

import 'dart:async';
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

  testWidgets('an agent edits the open project live', (tester) async {
    final dir = Directory.systemTemp.createTempSync('r3d').path;
    final store = ProjectStore(projectsDir: dir, libraryDir: dir);
    File('$dir/tour-seen').createSync();
    final engine = Engine.open(
      path: await store.create(
        name: 'Skirt',
        body: store.standardBody(),
        template: 'a_line_skirt',
      ),
    );
    await tester.pumpWidget(Rustle3dApp(store: store, engine: engine));
    Future<void> frames([int n = 20]) async {
      for (var i = 0; i < n; i++) {
        await tester.pump(const Duration(milliseconds: 50));
      }
    }

    await frames();
    // The skirt's pieces, listed in the panel on the right.
    final pieces = find.byWidgetPredicate(
      (w) => switch (w.key) {
        ValueKey(:final String value) => value.startsWith('pieceLine:'),
        _ => false,
      },
    );
    await tester.tap(find.byKey(const ValueKey('garmentFold:garment:1')));
    await frames();
    expect(pieces, findsNWidgets(3));

    await tester.tap(find.byKey(const ValueKey('agentsButton')));
    await frames();
    expect(find.text('Agents are not allowed'), findsOneWidget);
    final config = tester.widget<SelectableText>(
      find.byKey(const ValueKey('agentsConfig')),
    );
    expect(config.data, contains('"args": ["mcp", "--attach"]'));
    // For desktop assistants that install extensions: a file to save
    // instead of settings to copy.
    await tester.tap(find.text('Claude Desktop'));
    await frames();
    expect(find.byKey(const ValueKey('agentsSaveExtension')), findsOneWidget);
    expect(find.byKey(const ValueKey('agentsConfig')), findsNothing);
    await tester.tap(find.text('JSON'));
    await frames();
    await tester.tap(find.byKey(const ValueKey('agentsAllow')));
    await frames();
    expect(find.text('Agents: waiting'), findsOneWidget);
    expect(find.text('Waiting for an agent…'), findsOneWidget);
    final endpoint = jsonDecode(File('$dir/agent.json').readAsStringSync());

    // The agent: hello with the token, then MCP over newline JSON.
    final socket = await Socket.connect('127.0.0.1', endpoint['port'] as int);
    final replies = StreamIterator(
      socket
          .cast<List<int>>()
          .transform(utf8.decoder)
          .transform(const LineSplitter()),
    );
    Future<Map<String, dynamic>> next() async {
      await replies.moveNext().timeout(const Duration(seconds: 10));
      return jsonDecode(replies.current) as Map<String, dynamic>;
    }

    void send(Map<String, Object?> message) =>
        socket.write('${jsonEncode(message)}\n');

    socket.write('R3D-ATTACH ${endpoint['token']}\n');
    send({
      'jsonrpc': '2.0',
      'id': 1,
      'method': 'initialize',
      'params': {
        'protocolVersion': '2025-06-18',
        'capabilities': {},
        'clientInfo': {'name': 'test', 'version': '0'},
      },
    });
    expect((await next())['result']['serverInfo']['name'], 'rustle3d');
    send({'jsonrpc': '2.0', 'method': 'notifications/initialized'});
    send({
      'jsonrpc': '2.0',
      'id': 2,
      'method': 'tools/call',
      'params': {
        'name': 'panel_create_rect',
        'arguments': {'width': 200, 'height': 300},
      },
    });
    expect((await next())['result']['isError'], false);

    // The app shows it without being asked.
    await frames();
    expect(pieces, findsNWidgets(4));
    // On the toolbar button and in the dialog.
    expect(find.text('Agent connected'), findsNWidgets(2));

    // A piece a tool's dialog has picked, removed by the agent: it goes.
    // (The agents' dialog is over the bar.)
    Future<void> agent(int id, String tool, Map<String, Object?> args) async {
      send({
        'jsonrpc': '2.0',
        'id': id,
        'method': 'tools/call',
        'params': {'name': tool, 'arguments': args},
      });
      expect((await next())['result']['isError'], false);
      await frames();
    }

    final all = jsonDecode(engine.run(stepJson: '{"type":"panel.list"}'));
    final made = (all as List).last['id'] as String;
    engine.select(panels: [made]);
    await agent(10, 'panel_rename', {'panel': made, 'name': 'Patch'});
    final quilt = find.descendant(
      of: find.byKey(const ValueKey('bar_quilting')),
      matching: find.byType(GestureDetector),
    );
    tester.widget<GestureDetector>(quilt).onTap!();
    await frames();
    expect(find.text('1 selected'), findsOneWidget);
    await agent(11, 'panel_delete', {'panel': made, 'confirm': true});
    expect(find.text('Click pieces on the pattern'), findsOneWidget);
    final cancel = find.widgetWithText(TextButton, 'Cancel');
    tester.widget<TextButton>(cancel).onPressed!();
    await frames();

    // A long call: the app says what the agent does, and can stop it.
    send({
      'jsonrpc': '2.0',
      'id': 3,
      'method': 'tools/call',
      'params': {
        'name': 'simulate',
        'arguments': {'frames': 3600},
      },
    });
    final stop = find.byKey(const ValueKey('agentActivityStop'));
    for (var i = 0; i < 200 && stop.evaluate().isEmpty; i++) {
      // Real time too: the drape runs on its own threads.
      await tester.runAsync(
        () => Future<void>.delayed(const Duration(milliseconds: 50)),
      );
      await tester.pump(const Duration(milliseconds: 50));
    }
    expect(find.text('The agent is simulating the garment'), findsOneWidget);
    // The 3D view shows that drape, the app's own being paused.
    expect(engine.simulationStatus().timeS, greaterThan(0));
    expect(engine.simulationStatus().running, isFalse);
    // The project answers meanwhile.
    expect(jsonDecode(engine.run(stepJson: '{"type":"panel.list"}')), isList);
    // (The agents' dialog is over the card.)
    tester.widget<TextButton>(stop).onPressed!();
    final stopped = (await next())['result'];
    expect(stopped['isError'], true);
    expect(stopped['content'][0]['text'], contains('agent.stopped_by_user'));
    await frames();
    expect(stop, findsNothing);

    // The user disconnects it, then stops accepting agents.
    // The dialog scrolls in the test's small window.
    await tester.ensureVisible(find.text('Disconnect the agent'));
    await frames(2);
    await tester.tap(find.text('Disconnect the agent'));
    await frames();
    expect(find.text('Agents: waiting'), findsOneWidget);
    expect(
      await replies.moveNext().timeout(const Duration(seconds: 5)),
      isFalse,
    );
    await tester.ensureVisible(find.byKey(const ValueKey('agentsAllow')));
    await frames(2);
    await tester.tap(find.byKey(const ValueKey('agentsAllow')));
    await frames();
    await tester.tap(find.text('Close'));
    await frames();
    expect(find.text('Agents'), findsOneWidget);
    expect(File('$dir/agent.json').existsSync(), isFalse);
    socket.destroy();
  });
}
