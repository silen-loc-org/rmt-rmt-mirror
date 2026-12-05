@ExposedCopyVisibility
data class Tpl private constructor(private val t: String) {
    private val r = t.rep(F,
        { a -> a + "1" },
        { b ->
            b + "2"
        }).toRegex()

    private fun String.rep(x: String, f: (String) -> String, g: (String) -> String): String = g(f(this)) + x

    override fun toString(): String = r.pattern + G.pattern

    companion object {
        private val F = "x"
        private val G = "y+".toRegex() // note
        fun of(t: String) = Tpl(t)
    }
}

fun main() {
    println(Tpl.of("a"))
}
