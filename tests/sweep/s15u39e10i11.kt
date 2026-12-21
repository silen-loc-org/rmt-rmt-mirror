// Argument-less and argument-form collection factories over value classes of the module: mutableSetOf,
// mutableMapOf, hashSetOf, arrayListOf, setOf, emptyList, buildList.
@JvmInline
value class Label(val s: String)

@JvmInline
value class Qty(val n: Int)

class Bag(val items: MutableSet<Label> = mutableSetOf()) {
    fun add(l: Label) {
        items.add(l)
    }
}

fun tally(): MutableMap<Label, Qty> {
    val m = mutableMapOf<Label, Qty>()
    m[Label("t")] = Qty(7)
    return m
}

fun main() {
    val bag = Bag()
    bag.add(Label("a"))
    bag.add(Label("a"))
    println(bag.items)
    val s = mutableSetOf<Label>()
    s.add(Label("b"))
    println(s.size)
    println(tally())
    val h = hashSetOf<Label>()
    h.add(Label("e"))
    println(h.size)
    val a = arrayListOf<Label>()
    a.add(Label("f"))
    println(a)
    println(emptyList<Label>().size)
    println(setOf<Label>().size)
    println(setOf(Label("g"), Label("h")).size)
    val b = buildList<Label> {
        add(Label("i"))
    }
    println(b)
    val n = mutableSetOf<Label?>()
    n.add(null)
    println(n.size)
    println(mutableMapOf(Label("k") to Qty(6)))
}
