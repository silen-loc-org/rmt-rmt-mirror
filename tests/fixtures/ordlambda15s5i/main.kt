class QC(val priority: Double, val s: String)

fun run2(f: (String) -> Int): Int = f("ab")

fun run3(a: (String) -> Int, b: (Int) -> String): String = b(run2(a))

object H {
    private fun parse(v: String): Int = v.length

    private fun inject(v: Int): String = listOf(v).joinToString(", ") { it.toString() + "x" }

    private val LINK = run2 { it.length + 1 }

    val ACCEPT = run3(::parse, ::inject)
}

fun main() {
    println(H.ACCEPT)
    println(H.toString().length > 0)
}
