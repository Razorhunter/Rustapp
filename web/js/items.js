async function request(path = "", method = "GET", data) {
  const res = await fetch("/api/items" + path, {
    method,
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(data),
  });
  if (!res.ok) throw new Error((await res.text()) || "Permintaan gagal");
  if (res.status !== 204) return res.json();
}

function inventory() {
  return {
    items: [],
    search: "",
    filter: "Semua",
    draft: {},
    id: null,
    mode: "",
    busy: false,
    error: "",
    notice: "",
    status(q) {
      return q === 0 ? "Habis" : q <= 5 ? "Rendah" : "Cukup";
    },
    get visible() {
      const term = this.search.trim().toLowerCase();
      return this.items.filter(
        (i) =>
          (this.filter === "Semua" || this.status(i.qty) === this.filter) &&
          (i.name + " " + i.sku).toLowerCase().includes(term),
      );
    },
    async load() {
      this.error = "";
      this.busy = true;
      try {
        this.items = await request();
      } catch (e) {
        this.error = e.message;
      } finally {
        this.busy = false;
      }
    },
    open(item, del = false) {
      this.notice = "";
      this.error = "";
      this.id = item?.id ?? null;
      this.mode = del ? "Padam" : item ? "Edit" : "Tambah";
      this.draft = item
        ? { name: item.name, sku: item.sku, qty: item.qty }
        : { name: "", sku: "", qty: 0 };
      this.$refs.modal.showModal();
    },
    async submit() {
      if (this.busy) return;
      this.busy = true;
      this.error = "";
      try {
        const path = this.id ? "/" + this.id : "";
        if (this.mode === "Padam") {
          await request(path, "DELETE");
          this.items = this.items.filter((i) => i.id !== this.id);
          this.notice = "Item dipadam.";
        } else {
          const saved = await request(
            path,
            this.id ? "PUT" : "POST",
            this.draft,
          );
          this.items = this.id
            ? this.items.map((i) => (i.id === this.id ? saved : i))
            : [saved, ...this.items];
          this.search = "";
          this.filter = "Semua";
          this.notice = "Item disimpan.";
        }
        this.$refs.modal.close();
      } catch (e) {
        this.error = e.message;
      } finally {
        this.busy = false;
      }
    },
  };
}
