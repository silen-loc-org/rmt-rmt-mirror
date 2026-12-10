// `sortBy`/`sortByDescending` as statements: a `nop` on the closing line, and the next statement's line after it.
class R {
    val h = mutableListOf(3, 1, 2)

    fun last() {
        h.sortByDescending { it }
    }

    fun mid() {
        h.sortBy { it }
        println(h)
    }

    fun sortAsc(x: Int) {
        h.add(x)
        h.sortBy { -it }
    }
}

fun main() {
    val r = R()
    r.last()
    r.mid()
    r.sortAsc(5)
    println(r.h)
}
