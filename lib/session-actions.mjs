export function sessionActions(sourceAgent, currentAgent) {
  const sameAgent = sourceAgent === currentAgent;
  return {
    sourceAgent,
    currentAgent,
    sameAgent,
    resumeInCurrentChat: false,
    recommended: sameAgent ? 'open_original_agent' : 'analyze_in_current_agent',
    actions: [
      { id: 'analyze_in_current_agent', available: true, description: 'Read the source session and prepare a handoff for this agent; this does not resume the original session.' },
      { id: 'open_original_agent', availability: 'conditional', description: 'Open the original agent in a separate terminal to resume its own session, if installed and authenticated.' },
    ],
  };
}
