interface Cmp<T> {
    fun cmp(a: T, b: T): Int
}

class ByLength : Cmp<String> {
    override fun cmp(x: String, y: String) = x.length - y.length
}

fun main() {
    val o = object : Comparator<String> {
        override fun compare(a: String, b: String) = a.length - b.length
    }
    println(listOf("ccc", "a", "bb").sortedWith(o))
    val c: Cmp<String> = ByLength()
    println(c.cmp("a", "bb"))
}
