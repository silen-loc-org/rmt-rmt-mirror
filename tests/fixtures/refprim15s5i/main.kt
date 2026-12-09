fun run2(f: (String) -> Int): Int = f("ab")

fun run3(a: (String) -> Int, b: (Int) -> String): String = b(run2(a))

object H {
    fun parse(v: String): Int = v.length

    fun inject(v: Int): String = v.toString()

    val ACCEPT = run3(::parse, ::inject)
}

class K {
    fun size(v: String): Int = v.length
    fun twice(v: Int): Int = v * 2
    fun use(): Int = run2(::size)
}

fun main() {
    println(H.ACCEPT)
    println(K().use())
}
