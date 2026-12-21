// A member extension property of a class: a non-generic one and a generic one, read on the holder through `with`.
class Holder {
    val List<Int>.total: Int get() = size + 1
    val <T> List<T>.middle: T? get() = if (isEmpty()) null else this[size / 2]
}

fun main() {
    val h = Holder()
    val xs = listOf(5, 6, 7, 8)
    println(with(h) { xs.total })
    println(with(h) { xs.middle })
    println(with(h) { emptyList<String>().middle })
}
