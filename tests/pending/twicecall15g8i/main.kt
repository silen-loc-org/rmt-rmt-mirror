class Box(val v: Int) {
    inline fun twice(f: (Int) -> Int): Int {
        val a = f(v)
        return a + f(a)
    }
}

fun main() {
    val b = Box(3)
    println(b.twice { it + 10 })
}
