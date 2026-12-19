import { messageOf, session } from '../../session.svelte';

/**
 * One tab's save state. `run` calls the command once at a time, shows its refusal message, or
 * a short confirmation. The rules (what is valid, who may save) are checked in Rust.
 */
export class Saving {
  busy = $state(false);
  error = $state('');
  saved = $state('');

  async run(save: () => Promise<void>, confirmation: string): Promise<void> {
    if (this.busy) return;
    this.busy = true;
    this.error = '';
    this.saved = '';
    try {
      await save();
      this.saved = confirmation;
    } catch (failure) {
      if (!session.handle(failure)) {
        this.error = messageOf(failure);
      }
    } finally {
      this.busy = false;
    }
  }
}
