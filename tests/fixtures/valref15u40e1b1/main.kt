// A Kotlin fun interface over a value class over a reference (`Tag(String)`), through a generic call: the SAM
// is a class with the mangled method (`test-txdesME`) and a bridge that unboxes its argument.
fun interface Predicate<T> {
    fun test(t: T): Boolean
}

fun <T> filterWith(xs: List<T>, p: Predicate<T>) = xs.filter { p.test(it) }

@JvmInline
value class Tag(val name: String)

fun main() {
    val tags = listOf(Tag("a"), Tag("bb"), Tag("ccc"))
    println(filterWith(tags) { it.name.length > 1 }.size)
}
