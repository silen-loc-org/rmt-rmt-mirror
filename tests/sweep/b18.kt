// vararg with spread: sums, joins, merged lists, generic vararg, and a vararg in a constructor.
fun sumAll(vararg xs: Int): Int {
    var s = 0
    for (x in xs) s += x
    return s
}

fun joinWith(sep: String, vararg parts: String): String = parts.joinToString(sep)

fun <T> firstAndRest(first: T, vararg rest: T): Pair<T, List<T>> = first to rest.toList()

class Bag(vararg items: String) {
    private val contents: List<String> = items.toList()

    val count: Int get() = contents.size

    fun with(vararg more: String): Bag = Bag(*contents.toTypedArray(), *more)

    override fun toString(): String = contents.joinToString(",", "Bag[", "]")
}

fun maxOfVar(vararg values: Double): Double? =
    if (values.isEmpty()) null else values.maxOrNull()

fun formatRow(label: String, vararg cells: Any?): String =
    buildString {
        append(label)
        for (c in cells) {
            append(" | ")
            append(c?.toString() ?: "-")
        }
    }

fun main() {
    println(sumAll())
    println(sumAll(1))
    println(sumAll(1, 2, 3, 4))
    val nums = intArrayOf(10, 20, 30)
    println(sumAll(*nums))
    println(sumAll(*nums, 5))
    println(sumAll(5, *nums, *intArrayOf(1, 1)))

    println(joinWith("-", "a", "b", "c"))
    val parts = arrayOf("x", "y")
    println(joinWith("+", *parts, "z"))
    println(joinWith("/"))

    val (head, tail) = firstAndRest(1, 2, 3)
    println("head=$head tail=$tail")
    println(firstAndRest("solo"))

    val bag = Bag("pen", "ink")
    println(bag)
    println(bag.with("pad", "cap"))
    println(bag.count + bag.with().count)

    println(maxOfVar(1.5, -2.0, 9.25))
    println(maxOfVar())

    println(formatRow("row", 1, "two", null, 3.0))
    println(formatRow("empty"))
    val cells = listOf<Any?>(true, 'c')
    println(formatRow("list", *cells.toTypedArray()))

    val lists = listOf(listOf(1, 2), listOf(3))
    println(lists.flatMap { it }.let { sumAll(*it.toIntArray()) })
    val total = sumAll(*IntArray(5) { it * 2 })
    println(total)
    println(listOf("q", "r").let { joinWith(" ", *it.toTypedArray()) })
}
