// A generic extension property declared as a member of a class: its getter declares the type parameter.
class Holder {
    val <T> List<T>.middle: T? get() = if (isEmpty()) null else this[size / 2]
}

fun main() {
    val h = Holder()
    println(listOf(5, 6, 7, 8).run { h.run { middle } })
    println(with(h) { emptyList<String>().middle })
}
