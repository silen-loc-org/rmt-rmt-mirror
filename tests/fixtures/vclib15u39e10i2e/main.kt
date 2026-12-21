// `plusAssign` and `minusAssign` (`xs += m`, `xs -= m`, inline library calls, `add` and `remove`) over a value class of
// the module: a constructor `private val` `MutableList` in a class method, a local `MutableList`, a `var` `List` (the
// `plus` path), a `MutableSet`, an `Iterable` argument, a nullable element, and value classes over `Double`, `Int` and
// `String` (row 15u39e10i, lowered shape `plusAssign`; derived from kotlinc output).
@JvmInline
value class Meters(val value: Double)

@JvmInline
value class Tag(val n: Int)

@JvmInline
value class Label(val s: String)

class Inventory(private val slots: MutableList<Meters> = mutableListOf()) {
    fun add(m: Meters): Inventory {
        slots += m
        return this
    }

    fun drop(m: Meters): Inventory {
        slots -= m
        return this
    }

    fun size(): Int = slots.size
}

class Bag(val items: MutableSet<Label>) {
    fun put(l: Label) {
        items += l
        items -= l
        items += l
    }
}

fun local(): List<Tag> {
    val xs = mutableListOf<Tag>()
    xs += Tag(1)
    xs += Tag(2)
    xs -= Tag(1)
    return xs
}

fun labels(m: MutableList<Label>, l: Label) {
    m += l
    m -= l
}

fun many(xs: MutableList<Tag>, ys: List<Tag>) {
    xs += ys
    xs -= ys
}

fun nullableList(xs: MutableList<Label?>, l: Label?) {
    xs += l
    xs -= l
}

fun localVar(): List<Tag> {
    var xs: List<Tag> = listOf(Tag(0))
    xs += Tag(9)
    return xs
}

fun main() {
    val inv = Inventory()
    inv.add(Meters(1.5)).add(Meters(2.0))
    inv.drop(Meters(1.5))
    println(inv.size())
    println(local())
    val ls = mutableListOf<Label>()
    labels(ls, Label("a"))
    println(ls.size)
    val b = Bag(LinkedHashSet())
    b.put(Label("k"))
    println(b.items.size)
    val ts = mutableListOf<Tag>()
    many(ts, listOf(Tag(3), Tag(4)))
    println(ts)
    val ns = mutableListOf<Label?>()
    nullableList(ns, Label("z"))
    nullableList(ns, null)
    println(ns.size)
    println(localVar())
    val ms = mutableListOf<Meters>()
    ms += Meters(2.5)
    ms -= Meters(2.5)
    println(ms.isEmpty())
}
