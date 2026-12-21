@JvmInline
value class Label(val s: String)

@JvmInline
value class Qty(val n: Int)

class Bag(val items: MutableSet<Label> = mutableSetOf()) {
    fun add(l: Label) {
        items.add(l)
    }
}

fun main() {
    val bag = Bag()
    bag.add(Label("a"))
    println(bag.items)
    val s = mutableSetOf<Label>()
    s.add(Label("b"))
    println(s.size)
    val m = mutableMapOf<Label, Qty>()
    m[Label("c")] = Qty(1)
    println(m.size)
    val k = mutableMapOf<Qty, Label>()
    k[Qty(2)] = Label("d")
    println(k.size)
    val h = hashSetOf<Label>()
    h.add(Label("e"))
    println(h.size)
    val a = arrayListOf<Label>()
    a.add(Label("f"))
    println(a.size)
    val e = emptyList<Label>()
    println(e.size)
    val t = setOf<Label>()
    println(t.size)
    val b = buildList<Label> {
        add(Label("g"))
    }
    println(b.size)
}
