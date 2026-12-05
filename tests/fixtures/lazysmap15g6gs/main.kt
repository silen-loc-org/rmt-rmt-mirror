class St internal constructor(val d: String, val c: Boolean) {
    init {
        require(d.none { it == 'x' }) { "no x" }
    }

    companion object {
        val A = St("a", true)
        val B = St("b", false)

        val values by lazy {
            listOf(
                A,
                B
            ).filterNot { it.c }
        }

        fun first(c: Boolean) = values.firstOrNull { it.c == c }
    }
}

fun main() {
    println(St.values.size)
    println(St.first(false)?.d)
    println(twice(2))
}
