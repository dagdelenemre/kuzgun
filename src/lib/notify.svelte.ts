// Kısa bildirimler (kabuğun üst şeridinde gösterilir; içerik alanı yerel pencere olduğu için orada görünmez).

class Toasts {
  list = $state<{ id: number; text: string }[]>([]);
  private seq = 0;

  push(text: string, ms = 3500) {
    const id = ++this.seq;
    this.list = [...this.list, { id, text: String(text) }];
    setTimeout(() => (this.list = this.list.filter((x) => x.id !== id)), ms);
  }
}

export const toasts = new Toasts();

export function notify(text: string, ms = 3500) {
  toasts.push(text, ms);
}
