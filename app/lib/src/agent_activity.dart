// What an attached agent's call is doing (docs/specs/09-mcp-connector.md):
// a card over the views while a long one runs, the app staying usable.

import 'dart:async';

import 'package:material_ui/material_ui.dart';

import 'busy.dart';
import 'design/tokens.dart';
import 'i18n.dart';
import 'rust/api/engine.dart';

/// Shown only for calls longer than this: quick ones do not flash a card.
const _showAfterMs = 400;

/// How often the engine is asked.
const _pollEvery = Duration(milliseconds: 200);

/// Says what the agent is doing while one of its calls takes its time,
/// with its progress and a Stop button when it has them.
class AgentActivityCard extends StatefulWidget {
  const AgentActivityCard({super.key, required this.engine});

  final Engine engine;

  @override
  State<AgentActivityCard> createState() => _AgentActivityCardState();
}

class _AgentActivityCardState extends State<AgentActivityCard> {
  AgentActivity? _now;

  /// The call the user stopped: it ends in a moment.
  int? _stopped;
  Timer? _poll;

  @override
  void initState() {
    super.initState();
    _poll = Timer.periodic(_pollEvery, (_) => _read());
  }

  @override
  void dispose() {
    _poll?.cancel();
    super.dispose();
  }

  void _read() {
    AgentActivity? now;
    try {
      now = widget.engine.agentActivity();
    } on ApiError {
      // The call reports its own errors to the agent.
    }
    if (now != null && now.elapsedMs < _showAfterMs) now = null;
    if (now != _now) setState(() => _now = now);
  }

  void _stop(int id) {
    setState(() => _stopped = id);
    try {
      widget.engine.stopAgentActivity(id: id);
    } on ApiError {
      // It goes on; the card stays.
    }
  }

  String _title(L l, String tool) => switch (tool) {
    'simulate' => l.agentSimulating,
    'render_photo' => l.agentPhoto,
    'render_turntable' => l.agentVideo,
    'render_board' || 'render_3d' => l.agentLooking,
    _ when tool.startsWith('export_') => l.agentExporting,
    _ => l.agentWorking,
  };

  @override
  Widget build(BuildContext context) {
    final now = _now;
    if (now == null) return const SizedBox.shrink();
    final l = context.l;
    final p = Tokens.of(context);
    final part = now.total > 0 ? now.done / now.total : null;
    final sizes = now.task.endsWith('.sizes');
    return Material(
      key: const ValueKey('agentActivity'),
      color: p.surface,
      elevation: 6,
      borderRadius: BorderRadius.circular(Tokens.radius(context, 1)),
      child: SizedBox(
        width: 340,
        child: Padding(
          padding: const EdgeInsets.fromLTRB(
            Space.m,
            Space.s,
            Space.s,
            Space.s,
          ),
          child: Row(
            children: [
              Expanded(
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      _title(l, now.tool),
                      style: ts(
                        fontSize: 13,
                        fontWeight: FontWeight.w600,
                        color: p.text,
                      ),
                    ),
                    if (sizes)
                      Text(
                        sizesText(l, now.item, now.done, now.total),
                        style: ts(fontSize: 12, color: p.textMuted),
                      ),
                    const SizedBox(height: 6),
                    LinearProgressIndicator(
                      value: part,
                      color: p.accent,
                      backgroundColor: p.accentSoft,
                      minHeight: 4,
                      borderRadius: BorderRadius.circular(2),
                    ),
                  ],
                ),
              ),
              if (part != null && !sizes)
                SizedBox(
                  width: 48,
                  child: Text(
                    '${context.number(part * 100)} %',
                    textAlign: TextAlign.right,
                    style: ts(fontSize: 12, color: p.textMuted),
                  ),
                ),
              if (now.stoppable)
                TextButton(
                  key: const ValueKey('agentActivityStop'),
                  onPressed: _stopped == now.id ? null : () => _stop(now.id),
                  child: Text(l.busyStop),
                ),
            ],
          ),
        ),
      ),
    );
  }
}
