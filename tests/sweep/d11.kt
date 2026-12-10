// Star projections over generic classes, and code that reads them without knowing the type argument.
class Holder<T>(val item: T, val tags: List<T> = emptyList()) {
    fun describe(): String = "Holder(${item})"
}

class Cell<T : Any>(var value: T?) {
    fun get(): T? = value
    fun clear(): T? {
        val old = value
        value = null
        return old
    }
}

fun sizeOfAll(xs: List<List<*>>): List<Int> = xs.map { it.size }

fun firstNonNull(items: List<Any?>): Any? = items.firstOrNull { it != null }

fun countNulls(items: Collection<*>): Int = items.count { it == null }

fun describeHolder(h: Holder<*>): String = "item=${h.item} tags=${h.tags.size}"

fun describeAll(hs: List<Holder<*>>): List<String> = hs.map { describeHolder(it) }

@JvmInline
value class Label(val text: String)

fun <T> onlyTag(h: Holder<T>): T? = h.tags.firstOrNull()

fun main() {
    val lists: List<List<*>> = listOf(listOf(1, 2), listOf("a"), emptyList<Label>(), listOf(null, 'c'))
    println(sizeOfAll(lists))
    println(lists[3])
    println(lists.map { it.firstOrNull() })
    println(firstNonNull(listOf(null, Label("first"), 2)))
    println(firstNonNull(listOf(null, null)))
    println(countNulls(listOf(1, null, null)))
    println(countNulls(setOf<String?>(null)))

    val holders: List<Holder<*>> = listOf(
        Holder(1),
        Holder(Label("tag"), listOf(Label("x"), Label("y"))),
        Holder("plain", listOf("p")),
        Holder(null),
    )
    println(describeAll(holders))
    holders.forEach { println(it.describe()) }
    println(holders.map { it.item })
    println(holders.map { it.item?.javaClass == null })
    println(onlyTag(Holder(3.5, listOf(4.5))))
    println(onlyTag(Holder(Label("z"))))

    val cell: Cell<*> = Cell(Label("held"))
    println(cell.get())
    val cellInts = Cell<Int>(41)
    val star: Cell<*> = cellInts
    println(star.get())
    println(cellInts.clear())
    println(star.get())
    println(cellInts.get())

    val anyCells = listOf<Cell<*>>(Cell(1L), Cell("s"), Cell(Label("l")), Cell(false))
    println(anyCells.map { it.get() })
    println(anyCells.map { it.get() is Label })

    val mutable: MutableList<*> = mutableListOf(Label("m"), 2)
    println(mutable)
    println(mutable.size)
    val asAny: MutableList<Any?> = mutableListOf<Any?>(null)
    val starred: MutableList<*> = asAny
    println(starred.first())
    println(starred.isEmpty())
    val map: Map<String, *> = mapOf("a" to Label("k"), "b" to null, "c" to 'z')
    println(map)
    println(map.values.filterNotNull())
    println(map["a"])
    println(map.keys.sorted())
    val nested: Holder<Holder<*>> = Holder(Holder(Label("inner")))
    println(nested.item.describe())
    println(nested.item.item)
}
